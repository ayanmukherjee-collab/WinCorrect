use crate::Engine;
use std::{collections::BTreeSet, fs};
pub const ACTIONS: [&str; 6] = [
    "Pause or resume",
    "Open settings",
    "Toggle current app",
    "Switch typing method",
    "Show app status",
    "Quit WinCorrect",
];
pub const MODS: [&str; 4] = ["Ctrl+Alt", "Ctrl+Shift", "Alt+Shift", "Ctrl+Alt+Shift"];
pub const LABELS: [&str; 7] = [
    "Correct before punctuation",
    "Correct on Enter and Tab",
    "Expand contractions",
    "Remember undone corrections",
    "Show floating suggestions",
    "Suggest emoji",
    "Accept the first suggestion with Tab",
];
pub fn key_name(i: usize) -> String {
    if i < 26 {
        ((65 + i) as u8 as char).to_string()
    } else {
        format!("F{}", i - 25)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub flags: [bool; 7],
    pub learn: bool,
    pub close_to_tray: bool,
    pub windows_title: bool,
    pub looks: crate::skin::Looks,
    pub keys: [(usize, usize); 6],
    pub off: BTreeSet<String>,
    pub unicode: BTreeSet<String>,
}
impl Default for Settings {
    fn default() -> Self {
        let off=apps("cmd.exe,powershell.exe,pwsh.exe,windowsterminal.exe,conhost.exe,unrealeditor.exe,blender.exe,mstsc.exe");
        Self {
            learn: true,
            close_to_tray: false,
            windows_title: false,
            looks: crate::skin::DEFAULT,
            flags: [true, true, true, false, true, true, false],
            keys: [(0, 7), (0, 18), (0, 33), (0, 32), (0, 34), (0, 16)],
            off,
            unicode: BTreeSet::new(),
        }
    }
}
pub fn blocked(name: &str) -> bool {
    name.is_empty()
        || [
            "keepass.exe",
            "keepassxc.exe",
            "bitwarden.exe",
            "1password.exe",
            "wincorrect.exe",
            "credentialuibroker.exe",
            "logonui.exe",
        ]
        .contains(&name)
}
pub fn apps(s: &str) -> BTreeSet<String> {
    s.split([',', '\r', '\n', ';'])
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .map(|s| {
            if s.ends_with(".exe") {
                s
            } else {
                format!("{s}.exe")
            }
        })
        .collect()
}
impl Settings {
    pub fn action(&self, key: u32, ctrl: bool, alt: bool, shift: bool) -> Option<usize> {
        let m = match (ctrl, alt, shift) {
            (true, true, false) => 0,
            (true, false, true) => 1,
            (false, true, true) => 2,
            (true, true, true) => 3,
            _ => return None,
        };
        let k = match key {
            65..=90 => key - 65,
            112..=123 => key - 112 + 26,
            _ => return None,
        };
        self.keys.iter().position(|&p| p == (m, k as usize))
    }
    pub fn valid(&self) -> bool {
        self.keys
            .iter()
            .enumerate()
            .all(|(i, k)| k.0 < 4 && k.1 < 38 && !self.keys[..i].contains(k))
    }
    pub fn encode(&self) -> String {
        format!(
            "{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n",
            self.flags.map(|x| if x { "1" } else { "0" }).join(""),
            self.keys.map(|(m, k)| format!("{m} {k}")).join(" "),
            list(&self.off),
            list(&self.unicode),
            self.looks.map(|n| n.to_string()).join(" "),
            self.learn as u8,
            self.close_to_tray as u8,
            self.windows_title as u8
        )
    }
    pub fn save(&self) -> std::io::Result<()> {
        fs::write("data/settings.tmp", self.encode())?;
        fs::rename("data/settings.tmp", "data/settings.ini")
    }
    pub fn parse(s: &str) -> Option<Self> {
        let mut it = s.lines();
        let mut x = Self::default();
        let f = it.next()?;
        if !matches!(f.len(), 4 | 7) {
            return None;
        }
        for (v, c) in x.flags.iter_mut().zip(f.chars()) {
            *v = match c {
                '1' => true,
                '0' => false,
                _ => return None,
            }
        }
        let mut k = it.next()?.split_whitespace();
        for p in &mut x.keys {
            *p = (k.next()?.parse().ok()?, k.next()?.parse().ok()?)
        }
        x.off = apps(it.next()?);
        x.unicode = apps(it.next()?);
        if let Some(opts) = it.next() {
            for ((o, max), v) in x
                .looks
                .iter_mut()
                .zip([2, 2, 4, 2, 2])
                .zip(opts.split_whitespace())
            {
                if let Ok(n) = v.parse::<u8>() {
                    if n <= max {
                        *o = n
                    }
                }
            }
        }
        x.learn = it.next() != Some("0");
        x.close_to_tray = it.next() == Some("1");
        x.windows_title = it.next() == Some("1");
        x.valid().then_some(x)
    }
    pub fn load() -> Self {
        fs::read_to_string("data/settings.ini")
            .ok()
            .and_then(|s| Self::parse(&s))
            .unwrap_or_default()
    }
}
pub fn list(set: &BTreeSet<String>) -> String {
    set.iter().cloned().collect::<Vec<_>>().join(", ")
}
#[derive(Default)]
pub struct Track {
    word: String,
    prev: Vec<String>,
    dirty: bool,
    undo: Option<(String, String, char)>,
    correction: Option<crate::habits::Choice>,
    pub feedback: Option<(crate::habits::Choice, i8)>,
}
pub struct Edit {
    pub back: usize,
    pub text: String,
    pub key: u32,
}
impl Track {
    pub fn choices(&self, e: &Engine, emoji: bool) -> Vec<String> {
        if self.dirty
            || self.word.is_empty() && self.prev.is_empty()
            || self.word.bytes().skip(1).any(|b| b.is_ascii_uppercase())
        {
            return vec![];
        }
        e.predict(&self.prev, &self.word, 2, emoji)
    }
    pub fn selection(&self, e: &Engine, choice: &str) -> Option<crate::habits::Choice> {
        e.choice(&self.prev, choice)
    }
    pub fn complete(&mut self, choice: &str) -> Option<Edit> {
        if self.dirty || choice.is_empty() {
            return None;
        }
        let mut append = String::new();
        if choice.is_ascii() {
            let tail = choice.strip_prefix(&self.word.to_ascii_lowercase())?;
            if !choice.bytes().all(|b| b.is_ascii_lowercase()) {
                return None;
            }
            append.push_str(tail);
            crate::engine::remember(&mut self.prev, choice.to_owned());
        } else {
            if !self.word.is_empty() {
                append.push(' ')
            }
            append.push_str(choice);
            self.prev.clear();
        }
        append.push(' ');
        self.undo = None;
        self.word.clear();
        Some(Edit {
            back: 0,
            text: append,
            key: 0,
        })
    }

    pub fn reset(&mut self, dirty: bool) {
        *self = Self {
            dirty,
            ..Default::default()
        }
    }
    pub fn input(
        &mut self,
        e: &mut Engine,
        s: &Settings,
        k: u32,
        shift: bool,
        caps: bool,
    ) -> Option<Edit> {
        let undo = self.undo.take();
        let correction = self.correction.take();
        self.feedback = None;
        if (65..=90).contains(&k) {
            if self.word.len() == 32 {
                self.reset(true)
            } else if !self.dirty {
                self.word
                    .push((k as u8 + if shift ^ caps { 0 } else { 32 }) as char)
            }
            return None;
        }
        if k == 8 {
            if let Some((orig, fixed, d)) = undo {
                self.reset(false);
                e.ignore(&orig, s.flags[3]);
                self.feedback = correction.map(|key| (key, -4));
                return Some(Edit {
                    back: fixed.chars().count() + 1,
                    text: format!("{orig}{d}"),
                    key: 0,
                });
            }
            if self.word.pop().is_none() {
                self.reset(true)
            }
            return None;
        }
        let d = match (k, shift) {
            (32, _) => ' ',
            (9, _) => '\t',
            (13, _) => '\n',
            (188, false) => ',',
            (190, false) => '.',
            (186, false) => ';',
            (186, true) => ':',
            (191, true) => '?',
            (49, true) => '!',
            (48, true) => ')',
            (222, true) => '"',
            _ => {
                self.reset(true);
                return None;
            }
        };
        let w = std::mem::take(&mut self.word);
        let fix = if !w.is_empty() && !self.dirty {
            e.contractions = s.flags[2];
            let v = if k == 32
                || if k == 9 || k == 13 {
                    s.flags[1]
                } else {
                    s.flags[0]
                } {
                e.correct(&w, &self.prev, self.prev.is_empty())
            } else {
                None
            };
            if let Some(corrected) = v.as_ref() {
                self.correction = e.choice(&self.prev, corrected);
            } else if d.is_whitespace() || ".!?,;".contains(d) {
                self.feedback = e.choice(&self.prev, &w).map(|key| (key, 1));
            }
            crate::engine::remember(&mut self.prev, v.as_ref().unwrap_or(&w).to_lowercase());
            v
        } else {
            None
        };
        if ".!?\n\t".contains(d) {
            self.prev.clear()
        }
        self.dirty = !d.is_whitespace();
        let fixed = fix?;
        if k != 9 && k != 13 {
            self.undo = Some((w.clone(), fixed.clone(), d))
        }
        let prefix = w
            .bytes()
            .zip(fixed.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        Some(Edit {
            back: w.len() - prefix,
            text: fixed[prefix..].into(),
            key: k,
        })
    }
}
#[test]
fn close_preference() {
    let mut s = Settings::default();
    let old = s.encode().lines().take(6).collect::<Vec<_>>().join("\n");
    assert_eq!(Settings::parse(&old), Some(s.clone()));
    s.close_to_tray = true;
    s.windows_title = true;
    s.learn = false;
    assert_eq!(Settings::parse(&s.encode()), Some(s));
}

#[test]
fn settings() {
    let s = Settings::default();
    assert_eq!(Settings::parse(&s.encode()), Some(s.clone()));
    assert_eq!(s.action(119, true, true, false), Some(2));
    assert!(s.off.contains("cmd.exe"));
    let mut x = s;
    x.keys[2] = x.keys[1];
    assert!(!x.valid())
}
#[test]
fn typing() {
    let mut e = Engine::open().unwrap();
    let mut t = Track::default();
    let s = Settings::default();
    let mut type_keys = |keys: &str| {
        keys.bytes()
            .map(|k| t.input(&mut e, &s, k as u32, false, false))
            .last()
            .unwrap()
    };
    let edit = type_keys("TEH ").unwrap();
    assert_eq!((edit.back, edit.text), (2, "he".into()));
    assert_eq!(type_keys("\x08").unwrap().text, "teh ");
    assert!(type_keys("TEH ").is_none());
    assert!(type_keys("X\u{1f}WRLD ").is_none());
    assert!(type_keys("WRLD\r").is_some());
    assert!(type_keys("\x08").is_none());
}

#[test]
fn neural_completion() {
    let e = Engine::open().unwrap();
    let s = Settings::default();
    assert_eq!(e.model.as_ref().unwrap().vocab.len(), 3072);
    let legacy = s.encode().replacen("1110110", "1110", 1);
    assert_eq!(Settings::parse(&legacy), Some(s));
    let mut t = Track {
        word: "He".into(),
        prev: vec!["say".into()],
        ..Default::default()
    };
    assert!(t.choices(&e, true).iter().all(|w| w.starts_with("he")));
    assert!(t.complete("sorry").is_none());
    assert_eq!(t.complete("hello").unwrap().text, "llo ");
    assert_eq!(t.choices(&e, true)[0], "👋");
    assert!(!t.choices(&e, false).contains(&"👋".into()));
    assert_eq!(t.complete("👋").unwrap().text, "👋 ");
    t.reset(true);
    assert!(t.choices(&e, true).is_empty());
    assert!(t.complete("hello").is_none());
}
#[test]
fn samples() {
    let mut e = Engine::open().unwrap();
    for s in [
        "can you ",
        "how are ",
        "please send me ",
        "i love ",
        "i am ",
        "kya kar ",
        "kal mil",
        "kaise ",
        "aap kaise ",
        "good mor",
        "happy ",
        "hello ",
        "thank you ",
    ] {
        let v = e.preview(s);
        println!("{s} => {v:?}");
    }
}

#[test]
fn five_words() {
    let mut e = Engine::open().unwrap();
    let settings = Settings::default();
    let mut t = Track::default();
    for c in b"SO EVERYONE I WOULD LIKE TO " {
        t.input(&mut e, &settings, *c as u32, false, false);
    }
    assert_eq!(t.prev, ["everyone", "i", "would", "like", "to"]);
    assert_eq!(t.choices(&e, false)[0], "thank");
    assert_eq!(e.correct("thnk", &t.prev, false).as_deref(), Some("thank"));
    let m = e.model.as_ref().unwrap();
    let h = m.state(&t.prev);
    t.prev[0] = "sometimes".into();
    assert_ne!(h, m.state(&t.prev));
    assert_eq!(t.choices(&e, false)[0], "think");
    assert_eq!(e.correct("thnk", &t.prev, false).as_deref(), Some("think"));
    assert_eq!(e.preview("sometimes i would like to th").1[0], "think");
    t.complete("think").unwrap();
    assert_eq!(t.prev, ["i", "would", "like", "to", "think"]);
    t.input(&mut e, &settings, 190, false, false);
    assert!(t.prev.is_empty());
    t.reset(false);
    assert!(t.choices(&e, false).is_empty());
}
