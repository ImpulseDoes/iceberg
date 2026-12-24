use crate::archive::Archive;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
};

const PREFIX: &str = "assets/minecraft/";
const LIMIT: u64 = 1 << 20;

pub struct Pack(Archive);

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
        Archive::open(jar, &|name| name.strip_prefix(PREFIX).is_some_and(|n| n.starts_with("textures/") || n.starts_with("models/"))).map(Self)
    }

    fn has(&self, name: &str) -> bool {
        self.0.has(&format!("{PREFIX}{name}"))
    }

    fn read(&mut self, name: &str) -> Option<Vec<u8>> {
        self.0.read(&format!("{PREFIX}{name}"), LIMIT)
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
    use crate::archive::zip;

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

        let files: Vec<_> = files.map(|(name, text)| (format!("{PREFIX}{name}"), text)).into();
        let files: Vec<_> = files.iter().map(|(name, text)| (name.as_str(), *text)).collect();

        fs::write(folder.join("26.4.1.jar"), zip(&files)).unwrap();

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