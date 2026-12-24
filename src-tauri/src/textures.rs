use base64::{engine::general_purpose::STANDARD, Engine};
use flate2::read::DeflateDecoder;
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::Path,
};

const PREFIX: &str = "assets/minecraft/";
const LIMIT: u64 = 1 << 20;

struct Entry {
    at: u64,
    packed: u64,
    deflated: bool,
}

pub struct Pack {
    file: File,
    entries: HashMap<String, Entry>,
}

fn number(bytes: &[u8], at: usize, size: usize) -> Option<u64> {
    Some(bytes.get(at..at + size)?.iter().rev().fold(0, |all, b| all << 8 | u64::from(*b)))
}

fn bare(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}

fn packs(root: &Path) -> impl Iterator<Item = Pack> {

    let mut jars: Vec<_> = fs::read_dir(root.join("versions"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {

            let jar = e.path().join(format!("{}.jar", e.file_name().to_string_lossy()));
            let time = fs::metadata(&jar).ok()?.modified().ok()?;

            Some((time, jar))
        })
        .collect();

    jars.sort_by(|a, b| b.cmp(a));
    jars.into_iter().filter_map(|(_, jar)| Pack::open(&jar))
}

pub fn gather(root: &Path, mut names: Vec<String>) -> BTreeMap<String, String> {

    let mut out = BTreeMap::new();

    for mut pack in packs(root) {

        names.retain(|name| match pack.picture(&format!("block/{name}")) {
            Some(picture) => out.insert(name.clone(), picture).is_some(),
            None => true,
        });

        if names.is_empty() {
            break;
        }
    }

    out
}

impl Pack {
    pub fn newest(root: &Path) -> Option<Self> {
        packs(root).find(|p| p.has("textures/block/blue_ice.png"))
    }

    fn open(jar: &Path) -> Option<Self> {

        let mut file = File::open(jar).ok()?;
        let size = file.metadata().ok()?.len();
        let mut tail = Vec::new();

        file.seek(SeekFrom::Start(size.saturating_sub(66_000))).ok()?;
        file.read_to_end(&mut tail).ok()?;

        let end = tail.windows(4).rposition(|w| w == b"PK\x05\x06")?;
        let length = number(&tail, end + 12, 4)?;
        let mut list = Vec::new();

        file.seek(SeekFrom::Start(number(&tail, end + 16, 4)?)).ok()?;
        (&mut file).take(length).read_to_end(&mut list).ok()?;

        let mut entries = HashMap::new();
        let mut at = 0;

        while list.get(at..at + 4) == Some(b"PK\x01\x02") {

            let [name, extra, comment] = [28, 30, 32].map(|o| number(&list, at + o, 2).unwrap_or(0) as usize);
            let title = String::from_utf8_lossy(list.get(at + 46..at + 46 + name)?);

            if let Some(short) = title.strip_prefix(PREFIX).filter(|n| n.starts_with("textures/") || n.starts_with("models/")) {
                entries.insert(short.to_string(), Entry { at: number(&list, at + 42, 4)?, packed: number(&list, at + 20, 4)?, deflated: number(&list, at + 10, 2)? == 8 });
            }

            at += 46 + name + extra + comment;
        }

        Some(Self { file, entries })
    }

    fn has(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }

    fn read(&mut self, name: &str) -> Option<Vec<u8>> {

        let entry = self.entries.get(name)?;
        let mut head = [0; 30];

        self.file.seek(SeekFrom::Start(entry.at)).ok()?;
        self.file.read_exact(&mut head).ok()?;
        self.file.seek(SeekFrom::Current((number(&head, 26, 2)? + number(&head, 28, 2)?) as i64)).ok()?;

        let raw = (&mut self.file).take(entry.packed);
        let mut out = Vec::new();

        if entry.deflated {
            DeflateDecoder::new(raw).take(LIMIT).read_to_end(&mut out).ok()?;
        } else {
            raw.take(LIMIT).read_to_end(&mut out).ok()?;
        }

        Some(out)
    }

    fn picture(&mut self, name: &str) -> Option<String> {

        let bytes = self.read(&format!("textures/{}.png", bare(name)))?;

        Some(format!("data:image/png;base64,{}", STANDARD.encode(bytes)))
    }

    pub fn item(&mut self, id: &str) -> Option<Vec<String>> {

        let id = bare(id);

        self.picture(&format!("item/{id}")).map(|p| vec![p]).or_else(|| self.block(id))
    }

    pub fn egg(&mut self, id: &str) -> Option<Vec<String>> {
        self.picture(&format!("item/{}_spawn_egg", bare(id))).map(|p| vec![p])
    }

    pub fn block(&mut self, id: &str) -> Option<Vec<String>> {

        let id = bare(id);
        let mut next = [id.to_string(), format!("{id}_inventory")].into_iter().map(|n| format!("block/{n}")).find(|n| self.has(&format!("models/{n}.json")));
        let mut slots: BTreeMap<String, String> = BTreeMap::new();

        for _ in 0..8 {

            let Some(name) = next.take() else { break };
            let Some(model) = self.read(&format!("models/{name}.json")).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { break };

            for (slot, value) in model["textures"].as_object().into_iter().flatten() {
                if let Some(value) = value.as_str().or(value["sprite"].as_str()) {
                    slots.entry(slot.clone()).or_insert_with(|| value.to_string());
                }
            }

            next = model["parent"].as_str().map(|p| bare(p).to_string());
        }

        let find = |names: &[&str]| {

            let mut value = names.iter().find_map(|n| slots.get(*n))?;

            for _ in 0..8 {

                let Some(slot) = value.strip_prefix('#') else { return Some(value.clone()) };
                value = slots.get(slot)?;
            }

            None
        };

        if let (Some(top), Some(left), Some(right)) = (find(&["up", "top", "all"]), find(&["north", "front", "side", "all"]), find(&["east", "side", "all"])) {
            return [top, left, right].iter().map(|n| self.picture(n)).collect();
        }

        let flat = find(&["cross", "crop", "plant", "texture", "torch", "wall"]);

        self.picture(&format!("block/{id}")).or_else(|| self.picture(&flat?)).map(|p| vec![p])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn jar(files: &[(&str, &str)]) -> Vec<u8> {

        let (mut out, mut list) = (Vec::new(), Vec::new());

        for (name, text) in files {

            let name = format!("{PREFIX}{name}");
            let sizes = [(text.len() as u32).to_le_bytes(), (text.len() as u32).to_le_bytes()].concat();
            let at = out.len() as u32;

            out.extend([b"PK\x03\x04".as_slice(), &[0; 14], &sizes, &(name.len() as u16).to_le_bytes(), &[0; 2], name.as_bytes(), text.as_bytes()].concat());
            list.extend([b"PK\x01\x02".as_slice(), &[0; 16], &sizes, &(name.len() as u16).to_le_bytes(), &[0; 12], &at.to_le_bytes(), name.as_bytes()].concat());
        }

        let at = out.len() as u32;

        out.extend([list.as_slice(), b"PK\x05\x06", &[0; 8], &(list.len() as u32).to_le_bytes(), &at.to_le_bytes(), &[0; 2]].concat());

        out
    }

    #[test]
    fn finds_the_faces_of_a_block() {

        let root = std::env::temp_dir().join(format!("iceberg-test-{}-textures", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let folder = root.join("versions/26.4.1");

        fs::create_dir_all(&folder).unwrap();
        assert!(Pack::newest(&root).is_none());

        let files = [
            ("textures/block/blue_ice.png", "ice"),
            ("textures/block/log.png", "bark"),
            ("textures/block/log_top.png", "rings"),
            ("textures/item/stick.png", "stick"),
            ("textures/item/spider_spawn_egg.png", "egg"),
            ("models/block/log.json", r##"{"parent":"minecraft:block/column","textures":{"end":"minecraft:block/log_top","side":"block/log"}}"##),
            ("models/block/column.json", r##"{"textures":{"up":"#end","north":"#side","east":"#side"}}"##),
            ("models/block/loop.json", r##"{"parent":"block/loop","textures":{"up":"#up","north":"#up","east":"#up"}}"##),
        ];

        File::create(folder.join("26.4.1.jar")).unwrap().write_all(&jar(&files)).unwrap();

        let mut pack = Pack::newest(&root).unwrap();
        let png = |text: &str| format!("data:image/png;base64,{}", STANDARD.encode(text));

        assert_eq!(pack.block("minecraft:log"), Some(vec![png("rings"), png("bark"), png("bark")]));
        assert_eq!(pack.block("blue_ice"), Some(vec![png("ice")]));
        assert_eq!((pack.item("minecraft:stick"), pack.egg("minecraft:spider")), (Some(vec![png("stick")]), Some(vec![png("egg")])));
        assert_eq!(gather(&root, vec!["log".into(), "missing".into()]), BTreeMap::from([("log".into(), png("bark"))]));
        assert_eq!((pack.block("loop"), pack.block("missing"), pack.egg("missing")), (None, None, None));

        drop(pack);
        fs::write(folder.join("26.4.1.jar"), "not a jar").unwrap();
        assert!(Pack::newest(&root).is_none());

        fs::remove_dir_all(root).unwrap();
    }
}