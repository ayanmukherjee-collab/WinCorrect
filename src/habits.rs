use crate::neural::Model;
use std::{
    fs, io,
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};

const LIMIT: usize = 1024;
const MAX_FILE: u64 = 32 * 1024;
#[derive(Default)]
pub struct Habits {
    pub enabled: bool,
    pub failed: bool,
    dirty: bool,
    path: Option<PathBuf>,
    model_id: u32,
    words: Vec<i8>,
    pairs: Vec<(u16, u16, i8)>,
    steps: u16,
}
#[derive(Clone, Copy)]
pub struct Choice {
    previous: u16,
    word: u16,
}

impl Habits {
    pub fn open(model: &Model, enabled: bool) -> Self {
        let path = std::env::var_os("LOCALAPPDATA")
            .map(|p| PathBuf::from(p).join("Swar").join("preferences.bin"));
        let mut h = Self {
            enabled,
            path,
            model_id: model.checksum,
            words: vec![0; model.vocab.len()],
            ..Default::default()
        };
        if let Err(error) = h.read() {
            h.failed = error.kind() != io::ErrorKind::NotFound;
        }
        h
    }
    fn file(&self) -> io::Result<&PathBuf> {
        self.path
            .as_ref()
            .ok_or_else(|| io::Error::other("Local app data unavailable"))
    }
    fn read(&mut self) -> io::Result<()> {
        let file = self.file()?;
        if fs::metadata(file)?.len() > MAX_FILE {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let raw = protect(&fs::read(file)?, false)?;
        let end = 10 + self.words.len();
        if raw.len() < end
            || &raw[..4] != b"SWP1"
            || raw[4..8] != self.model_id.to_le_bytes()
            || (raw.len() - end) % 5 != 0
            || raw.len() > end + 5 * LIMIT
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.steps = u16::from_le_bytes([raw[8], raw[9]]) % 512;
        for (score, &byte) in self.words.iter_mut().zip(&raw[10..end]) {
            *score = byte as i8;
        }
        for row in raw[end..].chunks_exact(5) {
            let a = u16::from_le_bytes([row[0], row[1]]);
            let b = u16::from_le_bytes([row[2], row[3]]);
            if (a.max(b) as usize) < self.words.len() && a >= 2 && b >= 2 {
                self.pairs.push((a, b, row[4] as i8));
            }
        }
        Ok(())
    }
    pub fn can_clear(&self) -> bool {
        self.failed
            || self.steps != 0
            || !self.pairs.is_empty()
            || self.words.iter().any(|&v| v != 0)
            || self.path.as_ref().is_some_and(|p| p.exists())
    }
    pub fn clear(&mut self) -> io::Result<()> {
        let file = self.file()?;
        for f in [file.clone(), file.with_extension("tmp")] {
            if let Err(e) = fs::remove_file(f) {
                if e.kind() != io::ErrorKind::NotFound {
                    return Err(e);
                }
            }
        }
        self.words.fill(0);
        self.pairs.clear();
        self.steps = 0;
        self.failed = false;
        self.dirty = false;
        Ok(())
    }
    pub fn flush(&mut self) {
        if !self.dirty {
            return;
        }
        self.failed = self.save().is_err();
        self.dirty = self.failed;
    }
    fn save(&self) -> io::Result<()> {
        let file = self.file()?;
        let mut data = b"SWP1".to_vec();
        data.extend(self.model_id.to_le_bytes());
        data.extend(self.steps.to_le_bytes());
        data.extend(self.words.iter().map(|&v| if v == 1 { 0 } else { v as u8 }));
        let mut pairs = self.pairs.clone();
        pairs.sort_unstable();
        for (a, b, count) in pairs {
            if count == 1 {
                continue;
            }
            data.extend(a.to_le_bytes());
            data.extend(b.to_le_bytes());
            data.push(count as u8);
        }
        let encrypted = protect(&data, true)?;
        fs::create_dir_all(file.parent().unwrap())?;
        let tmp = file.with_extension("tmp");
        fs::write(&tmp, encrypted)?;
        fs::rename(tmp, file)
    }
    pub fn counts(&self) -> (usize, usize) {
        (
            self.words.iter().filter(|&&v| v >= 2).count(),
            self.pairs.iter().filter(|p| p.2 >= 2).count(),
        )
    }
    pub fn observe(&mut self, key: Choice, weight: i8) {
        if !self.enabled {
            return;
        }
        self.steps += 1;
        if self.steps == 512 {
            self.steps = 0;
            for v in &mut self.words {
                *v /= 2
            }
            for p in &mut self.pairs {
                p.2 /= 2
            }
            self.pairs.retain(|p| p.2 != 0);
        }
        let word = &mut self.words[key.word as usize];
        *word = (*word + weight).clamp(0, 24);
        if key.previous >= 2 {
            if let Some(row) = self
                .pairs
                .iter_mut()
                .find(|r| r.0 == key.previous && r.1 == key.word)
            {
                row.2 = (row.2 + weight).clamp(-9, 24);
            } else {
                if self.pairs.len() == LIMIT {
                    let (i, _) = self
                        .pairs
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, p)| p.2.abs())
                        .unwrap();
                    self.pairs.remove(i);
                }
                self.pairs.push((key.previous, key.word, weight));
            }
        }
        self.dirty = true;
    }
    fn pair(&self, key: Choice) -> i8 {
        self.pairs
            .iter()
            .find(|r| r.0 == key.previous && r.1 == key.word)
            .map_or(0, |r| r.2)
    }
    pub fn adjustment(&self, key: Choice) -> f64 {
        let n = self.pair(key);
        let word = self.words[key.word as usize];
        let personal = if word >= 2 {
            word.min(10) as f64 * 0.044
        } else {
            0.
        };
        personal
            + if n == 1 {
                0.
            } else {
                n.clamp(-6, 6) as f64 * 0.22
            }
    }
    pub fn rank(&self, m: &Model, prev: &[String], prefix: &str, items: &mut Vec<String>) {
        let last = previous(m, prev);
        let mut best = None;
        let mut most = 1;
        for &(a, b, n) in &self.pairs {
            let w = &m.vocab[b as usize];
            if a == last && n > most && w.starts_with(prefix) && w != prefix {
                most = n;
                best = Some(w);
            }
        }
        if best.is_none() && prefix.len() >= 2 {
            most = 2;
            for (id, &n) in self.words.iter().enumerate() {
                if n > most && m.vocab[id].starts_with(prefix) && m.vocab[id] != prefix {
                    best = Some(&m.vocab[id]);
                    most = n;
                }
            }
        }
        if let Some(word) = best {
            items.retain(|x| x != word);
            items.insert(0, word.clone());
        }
    }
}
fn previous(m: &Model, prev: &[String]) -> u16 {
    prev.last().and_then(|s| m.lookup(s)).unwrap_or(0) as u16
}
impl crate::Engine {
    pub fn choice(&self, prev: &[String], w: &str) -> Option<Choice> {
        if !self.habits.enabled {
            return None;
        }
        let m = self.model.as_ref()?;
        let id = m.lookup(&w.to_ascii_lowercase())?;
        (id >= 2).then_some(Choice {
            previous: previous(m, prev),
            word: id as u16,
        })
    }
}
fn protect(data: &[u8], seal: bool) -> io::Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr().cast_mut(),
    };
    unsafe {
        let mut out = std::mem::zeroed();
        let ok = if seal {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(result)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        typing::{Settings, Track},
        Engine,
    };
    fn profile(e: &Engine) -> Habits {
        let m = e.model.as_ref().unwrap();
        Habits {
            enabled: true,
            model_id: m.checksum,
            words: vec![0; m.vocab.len()],
            ..Default::default()
        }
    }
    #[test]
    fn repeated_choices_and_reset() {
        let mut e = Engine::open().unwrap();
        e.habits = profile(&e);
        let path =
            std::env::temp_dir().join(format!("swar-test-{}-learning.bin", std::process::id()));
        assert!(!path.exists());
        e.habits.path = Some(path.clone());
        let ctx = ["good".to_owned()];
        let initial = e.predict(&ctx, "", 2, false);
        assert_ne!(initial[0], "night");
        let key = e.choice(&ctx, "night").unwrap();
        assert!(e.choice(&ctx, "nondictionaryphrase").is_none());
        let mut t = Track::default();
        for round in 1..=2 {
            t.reset(false);
            for &k in b"GOOD NIGHT " {
                t.input(&mut e, &Settings::default(), k as u32, false, false);
                if let Some((key, weight)) = t.feedback.take() {
                    e.habits.observe(key, weight)
                }
            }
            if round == 1 {
                assert_eq!(e.predict(&ctx, "", 2, false), initial);
            }
        }
        assert_eq!(e.predict(&ctx, "", 2, false)[0], "night");
        assert!(e.habits.adjustment(key) > 0.);
        let singleton = e.choice(&ctx, "morning").unwrap();
        e.habits.observe(singleton, 1);
        e.habits.flush();
        assert!(!e.habits.failed);
        println!("Profile bytes {}", fs::metadata(&path).unwrap().len());
        let mut restored = profile(&e);
        restored.path = Some(path.clone());
        restored.read().unwrap();
        assert_eq!(restored.pair(singleton), 0);
        e.habits = restored;
        assert_eq!(e.predict(&ctx, "", 2, false)[0], "night");
        e.habits.enabled = false;
        e.habits.observe(key, -4);
        assert_eq!(e.predict(&ctx, "", 2, false), initial);
        e.habits.enabled = true;
        assert_eq!(e.habits.pair(key), 2);
        e.habits.observe(key, -4);
        assert!(e.habits.adjustment(key) < 0.);
        e.habits.observe(singleton, 3);
        assert_eq!(e.predict(&ctx, "", 2, false)[0], "morning");
        e.habits.clear().unwrap();
        assert!(!path.exists());
        assert!(!e.habits.can_clear());
        assert_eq!(e.predict(&ctx, "", 2, false), initial);
    }
    #[test]
    fn undo_feedback() {
        let mut e = Engine::open().unwrap();
        e.habits = profile(&e);
        let mut t = Track::default();
        for &k in b"IN TEH " {
            t.input(&mut e, &Settings::default(), k as u32, false, false);
        }
        assert!(t.feedback.is_none());
        let edit = t
            .input(&mut e, &Settings::default(), 8, false, false)
            .unwrap();
        assert_eq!(edit.text, "teh ");
        let (key, weight) = t.feedback.take().unwrap();
        e.habits.observe(key, weight);
        assert!(
            e.habits
                .adjustment(e.choice(&["in".into()], "the").unwrap())
                < 0.
        );
    }
    #[test]
    fn bounded_profile() {
        let mut e = Engine::open().unwrap();
        e.habits = profile(&e);
        for i in 2..1600 {
            let key = Choice {
                previous: i,
                word: i + 1,
            };
            for _ in 0..5 {
                e.habits.observe(key, 1)
            }
        }
        assert!(e.habits.pairs.len() <= LIMIT);
        assert_eq!(e.habits.words[2], 0);
        assert!(e.habits.words[1599] > 0);
    }

    #[test]
    fn personalized_replay() {
        let mut e = crate::Engine::open().unwrap();
        e.habits = profile(&e);
        let pairs = [
            ("good", "night"),
            ("thank", "god"),
            ("see", "you"),
            ("my", "home"),
            ("please", "call"),
            ("send", "me"),
            ("happy", "birthday"),
            ("hello", "world"),
            ("this", "morning"),
            ("your", "work"),
            ("go", "back"),
            ("i", "think"),
        ];
        let mut before = 0;
        let mut after = 0;
        for (a, b) in pairs {
            let ctx = vec![a.to_owned()];
            let key = e.choice(&ctx, b).unwrap();
            before += usize::from(e.predict(&ctx, "", 2, false)[0] == b);
            for _ in 0..3 {
                e.habits.observe(key, 1);
            }
            after += usize::from(e.predict(&ctx, "", 2, false)[0] == b);
        }
        println!(
            "Repeated pair replay: {before} to {after} of {}",
            pairs.len()
        );
        assert_eq!(after, pairs.len());
        e.habits.pairs.clear();
        e.habits.words.fill(0);
        let ctx = ["we".to_string()];
        assert_eq!(e.correct("lve", &ctx, false), None);
        let key = e.choice(&ctx, "love").unwrap();
        for _ in 0..6 {
            e.habits.observe(key, 1);
        }
        assert_eq!(e.correct("lve", &ctx, false).as_deref(), Some("love"));
        e.habits.enabled = false;
        assert_eq!(e.correct("lve", &ctx, false), None);
    }
}
