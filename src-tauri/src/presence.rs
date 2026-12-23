use serde_json::{json, Value};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    process,
    sync::{Condvar, Mutex, MutexGuard},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub const ID: &str = "1585404241298587800";
const LOGO: &str = "https://raw.githubusercontent.com/ImpulseDoes/iceberg/main/assets/logo/png/iceberg-mark-1024.png";
const PIPES: usize = 10;
const MOST: u32 = 1 << 16;
const PAUSE: Duration = Duration::from_secs(4);
const RETRY: Duration = Duration::from_secs(15);

static STATE: Mutex<State> = Mutex::new(State { place: String::new(), on: false, playing: false });
static CHANGED: Condvar = Condvar::new();

struct State {
    place: String,
    on: bool,
    playing: bool,
}

impl State {
    fn shown(&self) -> Option<String> {
        (self.on && !self.playing && !self.place.is_empty()).then(|| self.place.clone())
    }
}

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn change(edit: impl FnOnce(&mut State)) {
    edit(&mut state());
    CHANGED.notify_one();
}

pub fn enable(on: bool) {
    change(|s| s.on = on);
}

pub fn playing(playing: bool) {
    change(|s| s.playing = playing);
}

#[tauri::command]
pub fn presence(place: String) {
    change(|s| s.place = place.chars().take(100).collect());
}

pub fn start(on: bool) {

    enable(on);

    if !ID.is_empty() {
        thread::spawn(run);
    }
}

fn run() {

    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    let mut pipe: Option<File> = None;
    let mut sent: Option<String> = None;

    loop {

        let wanted = state().shown();

        if wanted.is_none() {
            (pipe, sent) = (None, None);
        }

        if let Some(place) = &wanted {

            pipe = pipe.or_else(|| connect(ID));

            let done = pipe.as_mut().is_some_and(|p| if sent == wanted { talk(p, 3, &json!({})).is_ok() } else { talk(p, 1, &activity(place, since)).is_ok() });

            if !done {
                pipe = None;
            }

            sent = wanted.clone().filter(|_| done);
        }

        let guard = state();
        let _ = CHANGED.wait_timeout_while(guard, RETRY, |s| s.shown() == wanted);

        if state().shown().is_some() && pipe.is_some() {
            thread::sleep(PAUSE);
        }
    }
}

fn activity(place: &str, since: u64) -> Value {
    json!({
        "cmd": "SET_ACTIVITY",
        "nonce": place,
        "args": {
            "pid": process::id(),
            "activity": {
                "details": place,
                "timestamps": { "start": since },
                "assets": { "large_image": LOGO, "large_text": "Iceberg Client" },
            },
        },
    })
}

fn connect(id: &str) -> Option<File> {

    (0..PIPES).find_map(|n| {

        let mut pipe = fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{n}")).ok()?;

        talk(&mut pipe, 0, &json!({ "v": 1, "client_id": id })).ok().map(|_| pipe)
    })
}

fn talk(pipe: &mut (impl Read + Write), kind: u32, body: &Value) -> io::Result<Value> {

    let body = body.to_string();
    let mut out = Vec::with_capacity(body.len() + 8);

    out.extend(kind.to_le_bytes());
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(body.as_bytes());

    pipe.write_all(&out)?;

    let mut head = [0; 8];

    pipe.read_exact(&mut head)?;

    let [reply, size] = [0, 4].map(|at| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]));

    if reply == 2 || size > MOST {
        return Err(io::ErrorKind::ConnectionRefused.into());
    }

    let mut text = vec![0; size as usize];

    pipe.read_exact(&mut text)?;

    Ok(serde_json::from_slice(&text)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{TcpListener, TcpStream};

    fn answer(kind: u32) -> TcpStream {

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        thread::spawn(move || {

            let (mut s, _) = listener.accept().unwrap();
            let mut head = [0; 8];

            s.read_exact(&mut head).unwrap();

            let mut body = vec![0; head[4] as usize + head[5] as usize * 256];

            s.read_exact(&mut body).unwrap();
            head[0] = kind as u8;
            s.write_all(&head).unwrap();
            s.write_all(&body).unwrap();
        });

        TcpStream::connect(address).unwrap()
    }

    #[test]
    fn speaks_to_discord() {

        let said = activity("Browsing mods", 5);

        assert_eq!(talk(&mut answer(1), 1, &said).unwrap(), said);
        assert_eq!(said["args"]["activity"]["details"], "Browsing mods");
        assert!(talk(&mut answer(2), 0, &json!({ "v": 1 })).is_err());
    }

    #[test]
    fn stays_quiet_when_told() {

        let state = |on, playing, place: &str| State { place: place.into(), on, playing }.shown();

        assert_eq!(state(true, false, "In the launcher").as_deref(), Some("In the launcher"));
        assert!(state(false, false, "a").is_none() && state(true, true, "a").is_none() && state(true, false, "").is_none());
    }
}