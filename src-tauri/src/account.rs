use crate::home::{home, store};
use base64::prelude::{Engine, BASE64_STANDARD, BASE64_URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    sync::atomic::{AtomicU64, Ordering::SeqCst},
    time::{Duration, Instant},
};
use tauri::{Manager, Url};

const CLIENT_ID: &str = "6754f0ea-1906-4fa4-b659-72fffd1511f0";
const SCOPE: &str = "XboxLive.signin offline_access";
const PATIENCE: Duration = Duration::from_secs(600);

struct Hosts {
    microsoft: String,
    xbox: String,
    xsts: String,
    minecraft: String,
}

impl Hosts {
    fn live() -> Self {
        Self {
            microsoft: "https://login.microsoftonline.com/consumers/oauth2/v2.0".into(),
            xbox: "https://user.auth.xboxlive.com".into(),
            xsts: "https://xsts.auth.xboxlive.com".into(),
            minecraft: "https://api.minecraftservices.com".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Profile {
    id: String,
    name: String,
    skin: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Saved {
    profile: Profile,
    token: String,
}

#[derive(Default)]
pub struct Turn(AtomicU64);

impl Turn {
    fn next(&self) -> u64 {
        self.0.fetch_add(1, SeqCst) + 1
    }

    fn is(&self, turn: u64) -> bool {
        self.0.load(SeqCst) == turn
    }
}

pub struct Session {
    pub id: String,
    pub name: String,
    pub token: String,
}

struct Refused {
    status: u16,
    body: Value,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(20)).user_agent("iceberg-client/0.1").build()
}

fn read_reply(reply: Result<ureq::Response, ureq::Error>) -> Result<Value, Refused> {

    match reply {
        Ok(r) => r.into_json().map_err(|_| Refused { status: 0, body: Value::Null }),
        Err(ureq::Error::Status(status, r)) => Err(Refused { status, body: r.into_json().unwrap_or(Value::Null) }),
        Err(_) => Err(Refused { status: 0, body: Value::Null }),
    }
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().into()
}

fn tokens(hosts: &Hosts, grant: &[(&str, &str)]) -> Result<(String, String), Refused> {

    let form = [&[("client_id", CLIENT_ID), ("scope", SCOPE)], grant].concat();
    let v = read_reply(agent().post(&format!("{}/token", hosts.microsoft)).send_form(&form))?;

    Ok((text(&v["access_token"]), text(&v["refresh_token"])))
}

fn explain(step: &str, r: Refused) -> String {

    if r.status == 0 {
        return "Could not reach Microsoft. Check your connection and try again.".into();
    }

    match (step, r.status, r.body["XErr"].as_u64()) {
        (_, _, Some(2148916233)) => "This Microsoft account has no Xbox profile yet. Create one at xbox.com and try again.".into(),
        (_, _, Some(2148916235)) => "Xbox Live isn't available in this account's country.".into(),
        (_, _, Some(2148916236 | 2148916237)) => "This account needs adult verification at xbox.com first.".into(),
        (_, _, Some(2148916238)) => "This is a child account. An adult has to add it to a Microsoft family first.".into(),
        (_, _, Some(2148916227)) => "This account is banned from Xbox Live.".into(),
        ("minecraft", 403, _) => "Mojang hasn't approved Iceberg for Minecraft sign-in yet.".into(),
        ("profile", 404, _) => "This account has no Minecraft: Java Edition profile. If you own the game, start it once in the official launcher.".into(),
        (_, 429, _) => "Too many sign-ins in a row. Wait a minute and try again.".into(),
        _ => format!("Sign-in failed at the {step} step (error {}).", r.status),
    }
}

fn enter(hosts: &Hosts, access: &str) -> Result<(Profile, String), String> {

    let agent = agent();
    let post = |url: String, body: Value| read_reply(agent.post(&url).set("Accept", "application/json").send_json(body));

    let xbox = post(
        format!("{}/user/authenticate", hosts.xbox),
        json!({
            "Properties": { "AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={access}") },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT",
        }),
    )
    .map_err(|r| explain("Xbox", r))?;

    let xsts = post(
        format!("{}/xsts/authorize", hosts.xsts),
        json!({
            "Properties": { "SandboxId": "RETAIL", "UserTokens": [xbox["Token"]] },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT",
        }),
    )
    .map_err(|r| explain("Xbox", r))?;

    let identity = format!("XBL3.0 x={};{}", text(&xsts["DisplayClaims"]["xui"][0]["uhs"]), text(&xsts["Token"]));
    let game = post(format!("{}/authentication/login_with_xbox", hosts.minecraft), json!({ "identityToken": identity })).map_err(|r| explain("minecraft", r))?;

    let profile = agent
        .get(&format!("{}/minecraft/profile", hosts.minecraft))
        .set("Authorization", &format!("Bearer {}", text(&game["access_token"])))
        .call();
    let profile = read_reply(profile).map_err(|r| explain("profile", r))?;
    let skin = profile["skins"].as_array().into_iter().flatten().find(|s| s["state"] == "ACTIVE");

    let profile = Profile {
        id: text(&profile["id"]),
        name: text(&profile["name"]),
        skin: skin.and_then(|s| s["url"].as_str()).map(|url| url.replacen("http://", "https://", 1)),
    };

    Ok((profile, text(&game["access_token"])))
}

fn secret() -> Result<String, String> {

    let mut bytes = [0; 32];

    getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;

    Ok(BASE64_URL_SAFE_NO_PAD.encode(bytes))
}

fn answer(mut stream: TcpStream, status: &str, message: &str) {

    let page = format!(
        "<!doctype html><meta charset=utf-8><title>Iceberg</title><style>body{{margin:0;height:100vh;display:grid;place-content:center;background:#071427;color:#f1f8fd;font:500 20px system-ui}}</style>{message}"
    );

    let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len());
}

fn wait_for_code(listener: &TcpListener, state: &str, wanted: impl Fn() -> bool) -> Result<Option<String>, String> {

    let start = Instant::now();

    listener.set_nonblocking(true).map_err(|e| e.to_string())?;

    while wanted() {

        if start.elapsed() > PATIENCE {
            return Err("Sign-in took too long. Try again.".into());
        }

        let Ok((mut stream, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(60));
            continue;
        };

        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));

        let mut request = Vec::new();
        let mut chunk = [0; 2048];

        while !request.windows(4).any(|w| w == b"\r\n\r\n") && request.len() < 32768 {
            match stream.read(&mut chunk) {
                Ok(n) if n > 0 => request.extend_from_slice(&chunk[..n]),
                _ => break,
            }
        }

        let request = String::from_utf8_lossy(&request);
        let path = request.split(' ').nth(1).unwrap_or_default();
        let url = Url::parse(&format!("http://localhost{path}")).ok();
        let get = |key: &str| url.iter().flat_map(|u| u.query_pairs()).find(|(k, _)| k == key).map(|(_, v)| v.into_owned());

        if get("state").as_deref() != Some(state) {
            answer(stream, "404 Not Found", "Nothing here.");
            continue;
        }

        if let Some(code) = get("code") {
            answer(stream, "200 OK", "All done. You can close this tab and go back to Iceberg.");
            return Ok(Some(code));
        }

        answer(stream, "200 OK", "Sign-in was cancelled. You can close this tab.");

        return Err("Sign-in was cancelled in the browser.".into());
    }

    Ok(None)
}

fn save(home: &Path, profile: &Profile, refresh: &str) -> Result<(), String> {

    let token = seal(refresh.as_bytes(), true).ok_or("Windows could not encrypt the sign-in.")?;
    let saved = Saved { profile: profile.clone(), token: BASE64_STANDARD.encode(token) };

    store(&home.join("account.json"), &serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?)
}

fn load(home: &Path) -> Option<Saved> {
    serde_json::from_str(&fs::read_to_string(home.join("account.json")).ok()?).ok()
}

#[cfg(windows)]
fn seal(data: &[u8], lock: bool) -> Option<Vec<u8>> {

    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB},
    };

    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };

    unsafe {

        let done = if lock {
            CryptProtectData(&input, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptUnprotectData(&input, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        };

        if done == 0 {
            return None;
        }

        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();

        LocalFree(out.pbData.cast());

        Some(bytes)
    }
}

#[cfg(not(windows))]
fn seal(_: &[u8], _: bool) -> Option<Vec<u8>> {
    None
}

#[tauri::command]
pub fn account(app: tauri::AppHandle) -> Result<Option<Profile>, String> {
    Ok(load(&home(&app)?).map(|s| s.profile))
}

#[tauri::command]
pub async fn sign_in(app: tauri::AppHandle) -> Result<Option<Profile>, String> {

    if CLIENT_ID.is_empty() {
        return Err("Sign-in isn't set up yet. This build has no Microsoft app ID.".into());
    }

    tauri::async_runtime::spawn_blocking(move || {

        let turn = app.state::<Turn>().next();
        let wanted = || app.state::<Turn>().is(turn);
        let hosts = Hosts::live();
        let home = home(&app)?;

        let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
        let redirect = format!("http://localhost:{}", listener.local_addr().map_err(|e| e.to_string())?.port());
        let (state, verifier) = (secret()?, secret()?);
        let challenge = BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier));

        let page = Url::parse_with_params(
            &format!("{}/authorize", hosts.microsoft),
            [
                ("client_id", CLIENT_ID),
                ("response_type", "code"),
                ("redirect_uri", &redirect),
                ("scope", SCOPE),
                ("state", &state),
                ("code_challenge", &challenge),
                ("code_challenge_method", "S256"),
                ("prompt", "select_account"),
            ],
        )
        .map_err(|e| e.to_string())?;

        tauri_plugin_opener::open_url(page, None::<&str>).map_err(|e| e.to_string())?;

        let Some(code) = wait_for_code(&listener, &state, wanted)? else { return Ok(None) };

        if let Some(window) = app.get_webview_window("main") {
            let _ = window.set_focus();
        }

        let grant = [("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", &redirect), ("code_verifier", &verifier)];
        let (access, refresh) = tokens(&hosts, &grant).map_err(|r| explain("Microsoft", r))?;
        let (profile, _) = enter(&hosts, &access)?;

        if !wanted() {
            return Ok(None);
        }

        save(&home, &profile, &refresh)?;

        Ok(Some(profile))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn renew(app: &tauri::AppHandle) -> Result<Option<(Profile, String)>, String> {

    let turn = app.state::<Turn>().next();
    let hosts = Hosts::live();
    let home = home(app)?;

    let Some(saved) = load(&home) else { return Ok(None) };

    let token = BASE64_STANDARD.decode(&saved.token).ok().and_then(|t| seal(&t, false)).and_then(|t| String::from_utf8(t).ok());
    let grant = [("grant_type", "refresh_token"), ("refresh_token", token.as_deref().unwrap_or_default())];

    let (access, refresh) = match tokens(&hosts, &grant) {
        Ok(pair) => pair,
        Err(r) if token.is_none() || r.body["error"] == "invalid_grant" => {

            if app.state::<Turn>().is(turn) {
                let _ = fs::remove_file(home.join("account.json"));
            }

            return Ok(None);
        }
        Err(r) => return Err(explain("Microsoft", r)),
    };

    if app.state::<Turn>().is(turn) {
        save(&home, &saved.profile, &refresh)?;
    }

    let (profile, token) = enter(&hosts, &access)?;

    if app.state::<Turn>().is(turn) {
        save(&home, &profile, &refresh)?;
    }

    Ok(Some((profile, token)))
}

pub fn session(app: &tauri::AppHandle) -> Result<Option<Session>, String> {
    Ok(renew(app)?.map(|(profile, token)| Session { id: profile.id, name: profile.name, token }))
}

#[tauri::command]
pub async fn refresh_account(app: tauri::AppHandle) -> Result<Option<Profile>, String> {

    tauri::async_runtime::spawn_blocking(move || Ok(renew(&app)?.map(|(profile, _)| profile)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn cancel_sign_in(turn: tauri::State<Turn>) {
    turn.next();
}

#[tauri::command]
pub fn sign_out(app: tauri::AppHandle, turn: tauri::State<Turn>) -> Result<(), String> {

    turn.next();

    match fs::remove_file(home(&app)?.join("account.json")) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(port: u16, path: &str) -> String {

        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let mut reply = String::new();

        write!(s, "GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
        let _ = s.read_to_string(&mut reply);

        reply
    }

    #[test]
    fn takes_only_its_own_code() {

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let browser = std::thread::spawn(move || [ask(port, "/favicon.ico"), ask(port, "/?code=evil&state=other"), ask(port, "/?code=a%2Fb&state=mine")]);

        assert_eq!(wait_for_code(&listener, "mine", || true), Ok(Some("a/b".into())));

        let replies = browser.join().unwrap();

        assert!(replies[0].starts_with("HTTP/1.1 404") && replies[1].starts_with("HTTP/1.1 404"));
        assert!(replies[2].starts_with("HTTP/1.1 200"));
    }

    #[test]
    fn stops_when_cancelled() {

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        assert_eq!(wait_for_code(&listener, "mine", || false), Ok(None));

        let browser = std::thread::spawn(move || ask(port, "/?error=access_denied&state=mine"));

        assert!(wait_for_code(&listener, "mine", || true).is_err());
        browser.join().unwrap();
    }

    fn fake(replies: Vec<(u16, Value)>) -> (Hosts, std::thread::JoinHandle<Vec<String>>) {

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());

        let server = std::thread::spawn(move || {
            replies
                .into_iter()
                .map(|(status, body)| {

                    let (mut s, _) = listener.accept().unwrap();
                    let mut seen = String::new();
                    let mut chunk = [0; 8192];

                    s.set_read_timeout(Some(Duration::from_millis(200))).unwrap();

                    while let Ok(n @ 1..) = s.read(&mut chunk) {
                        seen += &String::from_utf8_lossy(&chunk[..n]);
                    }

                    let body = body.to_string();

                    write!(s, "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();

                    seen
                })
                .collect()
        });

        (Hosts { microsoft: url.clone(), xbox: url.clone(), xsts: url.clone(), minecraft: url }, server)
    }

    #[test]
    fn walks_from_microsoft_to_minecraft() {

        let (hosts, server) = fake(vec![
            (200, json!({ "Token": "xbl" })),
            (200, json!({ "Token": "xsts", "DisplayClaims": { "xui": [{ "uhs": "hash" }] } })),
            (200, json!({ "access_token": "game" })),
            (200, json!({ "id": "f7c7", "name": "Steve", "skins": [{ "state": "INACTIVE", "url": "http://a/old" }, { "state": "ACTIVE", "url": "http://a/new" }] })),
        ]);

        let profile = enter(&hosts, "ms").unwrap().0;
        let seen = server.join().unwrap();

        assert_eq!(profile, Profile { id: "f7c7".into(), name: "Steve".into(), skin: Some("https://a/new".into()) });
        assert!(seen[0].contains("d=ms"));
        assert!(seen[1].contains("\"xbl\"") && seen[1].contains("rp://api.minecraftservices.com/"));
        assert!(seen[2].contains("XBL3.0 x=hash;xsts"));
        assert!(seen[3].contains("Bearer game"));
    }

    #[test]
    fn names_the_reason() {

        let (hosts, server) = fake(vec![(200, json!({ "Token": "xbl" })), (401, json!({ "XErr": 2148916238u64 }))]);

        assert!(enter(&hosts, "ms").unwrap_err().contains("child account"));
        server.join().unwrap();

        let refused = |step, status| explain(step, Refused { status, body: Value::Null });

        assert!(refused("minecraft", 403).contains("approved"));
        assert!(refused("profile", 404).contains("Java Edition"));
        assert!(refused("Xbox", 0).contains("connection"));
    }

    #[test]
    fn keeps_the_token_encrypted() {

        let home = std::env::temp_dir().join(format!("iceberg-test-{}-account", std::process::id()));
        let profile = Profile { id: "1".into(), name: "Steve".into(), skin: None };

        fs::create_dir_all(&home).unwrap();
        save(&home, &profile, "refresh-me").unwrap();

        let saved = load(&home).unwrap();
        let sealed = BASE64_STANDARD.decode(&saved.token).unwrap();

        assert_eq!(saved.profile, profile);
        assert!(!sealed.windows(10).any(|w| w == b"refresh-me"));
        assert_eq!(seal(&sealed, false).unwrap(), b"refresh-me");

        fs::remove_dir_all(home).unwrap();
    }
}