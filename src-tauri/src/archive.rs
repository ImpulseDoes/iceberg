use flate2::read::DeflateDecoder;
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::Path,
};

pub const LIMIT: u64 = 1 << 30;

struct Entry {
    at: u64,
    packed: u64,
    size: u64,
    deflated: bool,
}

pub struct Archive {
    file: File,
    entries: HashMap<String, Entry>,
}

fn number(bytes: &[u8], at: usize, size: usize) -> Option<u64> {
    Some(bytes.get(at..at + size)?.iter().rev().fold(0, |all, b| all << 8 | u64::from(*b)))
}

impl Archive {
    pub fn open(path: &Path, wanted: &dyn Fn(&str) -> bool) -> Option<Self> {

        let mut file = File::open(path).ok()?;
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

            if wanted(&title) {

                let entry = Entry {
                    at: number(&list, at + 42, 4)?,
                    packed: number(&list, at + 20, 4)?,
                    size: number(&list, at + 24, 4)?,
                    deflated: number(&list, at + 10, 2)? == 8,
                };

                entries.insert(title.into_owned(), entry);
            }

            at += 46 + name + extra + comment;
        }

        Some(Self { file, entries })
    }

    pub fn has(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }

    pub fn files(&self) -> impl Iterator<Item = (&str, u64)> {
        self.entries.iter().filter(|(name, _)| !name.ends_with('/')).map(|(name, entry)| (name.as_str(), entry.size))
    }

    pub fn read(&mut self, name: &str, limit: u64) -> Option<Vec<u8>> {

        let entry = self.entries.get(name)?;
        let mut head = [0; 30];

        self.file.seek(SeekFrom::Start(entry.at)).ok()?;
        self.file.read_exact(&mut head).ok()?;
        self.file.seek(SeekFrom::Current((number(&head, 26, 2)? + number(&head, 28, 2)?) as i64)).ok()?;

        let raw = (&mut self.file).take(entry.packed);
        let mut out = Vec::new();

        if entry.deflated {
            DeflateDecoder::new(raw).take(limit).read_to_end(&mut out).ok()?;
        } else {
            raw.take(limit).read_to_end(&mut out).ok()?;
        }

        Some(out)
    }

    pub fn unpack(&mut self, name: &str, to: &Path) -> Result<(), String> {

        let bytes = self.read(name, LIMIT).ok_or_else(|| format!("{name} is missing or damaged."))?;

        to.parent().map_or(Ok(()), fs::create_dir_all).and_then(|_| fs::write(to, bytes)).map_err(|e| format!("Could not save {}: {e}", to.display()))
    }
}

#[cfg(test)]
pub fn zip(files: &[(&str, &str)]) -> Vec<u8> {

    let (mut out, mut list) = (Vec::new(), Vec::new());

    for (name, text) in files {

        let sizes = [(text.len() as u32).to_le_bytes(), (text.len() as u32).to_le_bytes()].concat();
        let at = out.len() as u32;

        out.extend([b"PK\x03\x04".as_slice(), &[0; 14], &sizes, &(name.len() as u16).to_le_bytes(), &[0; 2], name.as_bytes(), text.as_bytes()].concat());
        list.extend([b"PK\x01\x02".as_slice(), &[0; 16], &sizes, &(name.len() as u16).to_le_bytes(), &[0; 12], &at.to_le_bytes(), name.as_bytes()].concat());
    }

    let at = out.len() as u32;

    out.extend([list.as_slice(), b"PK\x05\x06", &[0; 8], &(list.len() as u32).to_le_bytes(), &at.to_le_bytes(), &[0; 2]].concat());

    out
}