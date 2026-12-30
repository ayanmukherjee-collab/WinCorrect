use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Write,
};
type Set = HashSet<String>;
type Counts = (i64, i64);
fn lines(name: &str) -> Vec<String> {
    fs::read_to_string(format!("data/{name}.txt"))
        .unwrap_or_default()
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .map(str::to_owned)
        .collect()
}
fn skeleton(w: &str) -> String {
    let w = w
        .replace("ee", "i")
        .replace("oo", "u")
        .replace('w', "v")
        .replace("ph", "f")
        .replace('z', "j");
    let mut s = String::new();
    for c in w.chars() {
        if !s.ends_with(c) {
            s.push(c)
        }
    }
    if s.ends_with('n') && s.chars().rev().nth(1).is_some_and(|c| "aeiou".contains(c)) {
        s.pop();
    }
    s
}
fn hindi(w: &str) -> bool {
    ["bh", "jh", "kh", "aa", "unga", "ungi", "enge"]
        .iter()
        .any(|x| w.contains(x))
        || w.starts_with("dh")
        || ["iye", "oge", "ega", "egi"].iter().any(|x| w.ends_with(x))
}
fn keys(w: &str, l: usize) -> Vec<u32> {
    let s = &w.as_bytes()[..w.len().min(7)];
    let mut v = Vec::with_capacity(29);
    let hash = |b: &[u8]| crc32fast::hash(b) & 0x1ffff;
    v.push(hash(s));
    for i in 0..s.len() {
        let mut buf = [0; 7];
        buf[..i].copy_from_slice(&s[..i]);
        buf[i..s.len() - 1].copy_from_slice(&s[i + 1..]);
        v.push(hash(&buf[..s.len() - 1]));
        if l > 1 {
            for j in (i..s.len() - 1).rev() {
                buf.copy_within(j + 1..s.len() - 1, j);
                v.push(hash(&buf[..s.len() - 2]));
                buf[j..s.len() - 1].copy_from_slice(&s[j + 1..]);
            }
        }
    }
    v.sort_unstable();
    v.dedup();
    v
}
fn nearby(a: u8, b: u8) -> bool {
    let pos = |c| {
        for (r, row) in [b"qwertyuiop".as_slice(), b"asdfghjkl", b"zxcvbnm"]
            .iter()
            .enumerate()
        {
            if let Some(x) = row.iter().position(|&x| x == c) {
                return (r, x * 2 + r);
            }
        }
        (100, 100)
    };
    let (r, x) = pos(a);
    let (t, y) = pos(b);
    r.abs_diff(t) <= 1 && x.abs_diff(y) <= 2
}
// Banded optimal string alignment. Rank by number of edits first, penalty second.
fn cost(a: &str, b: &str, l: usize) -> Option<(usize, u16)> {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len().abs_diff(b.len()) > l || b.len() > 32 || !b.iter().all(u8::is_ascii_lowercase) {
        return None;
    }
    let mut freq = [0i8; 26];
    for c in b {
        freq[(c - b'a') as usize] += 1
    }
    let mut miss = 0;
    for c in a {
        let v = &mut freq[(c - b'a') as usize];
        *v -= 1;
        if *v < 0 {
            miss += 1;
            if miss > l {
                return None;
            }
        }
    }
    if b.len() + miss > a.len() + l {
        return None;
    }
    let mut rows = [[(40usize, 0u16); 33]; 3];
    for j in 0..=l {
        rows[0][j] = (j, 42 * j as u16)
    }
    let plus = |(n, p): (usize, u16), d: u16| (n + 1, p + d);
    for i in 1..=a.len() {
        let x = a[i - 1];
        let r = i % 3;
        let prev = (i + 2) % 3;
        rows[r][0] = (i, i as u16 * 42);
        for j in 1.max(i.saturating_sub(l))..=b.len().min(i + l) {
            let y = b[j - 1];
            let diag = rows[prev][j - 1];
            if x == y {
                rows[r][j] = diag;
                continue;
            }
            let mut z = plus(
                diag,
                if nearby(x, y) {
                    30
                } else if b"aeiou".contains(&x) && b"aeiou".contains(&y) {
                    40
                } else {
                    73
                },
            );
            if j < i + l {
                z = z.min(plus(
                    rows[prev][j],
                    if i > 1 && x == a[i - 2] { 10 } else { 45 },
                ))
            }
            if i < j + l {
                z = z.min(plus(
                    rows[r][j - 1],
                    if j > 1 && y == b[j - 2] { 10 } else { 42 },
                ))
            }
            if i > 1 && j > 1 && a[i - 2] == y && b[j - 2] == x {
                z = z.min(plus(rows[(i + 1) % 3][j - 2], 6))
            }
            rows[r][j] = z;
        }
    }
    let z = rows[a.len() % 3][b.len()];
    (z.0 <= l).then_some(z)
}
pub const HISTORY: usize = 5;
pub fn remember(prev: &mut Vec<String>, word: String) {
    if prev.len() == HISTORY {
        prev.remove(0);
    }
    prev.push(word)
}
fn recent(prev: &[String], n: usize) -> &[String] {
    &prev[prev.len().saturating_sub(n)..]
}

pub struct Engine {
    pub habits: crate::habits::Habits,
    db: Connection,
    known: Set,
    sk: Set,
    hi: HashMap<String, i64>,
    fix: HashMap<String, String>,
    forms: HashMap<String, String>,
    phrases: Set,
    custom: Vec<String>,
    index: Vec<(u32, u16)>,
    counts: HashMap<String, Counts>,
    pub contractions: bool,
    pub emojis: bool,
    pub model: Option<crate::neural::Model>,
    chat: HashMap<String, Vec<String>>,
    table: Option<Connection>,
}
impl Engine {
    pub fn preview(&mut self, s: &str) -> (String, Vec<String>) {
        let mut prev = Vec::<String>::new();
        let mut result = String::new();
        let mut prefix = String::new();
        for c in s.chars() {
            if c.is_ascii_alphabetic() {
                prefix.push(c);
                continue;
            }
            if !prefix.is_empty() {
                let w = self
                    .correct(&prefix, &prev, prev.is_empty())
                    .unwrap_or(std::mem::take(&mut prefix));
                result.push_str(&w);
                remember(&mut prev, w.to_lowercase());
            }
            result.push(c);
            if ".!?\n\t".contains(c) {
                prev.clear()
            }
        }
        result.push_str(&prefix);
        (result, self.predict(&prev, &prefix, 2, self.emojis))
    }
    fn table() -> Option<Connection> {
        let t = Connection::open_with_flags(
            "file:data/suggest.db?immutable=1",
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
        )
        .ok()?;
        t.execute_batch("PRAGMA cache_size=-160").ok()?;
        Some(t)
    }
    // 0 = original table, 1 = network, 2/3 = combined, 4 = cached table.
    pub fn predict(&self, prev: &[String], raw: &str, mode: u8, emojis: bool) -> Vec<String> {
        let prev = recent(prev, HISTORY);
        let prefix = raw.to_ascii_lowercase();
        let mut items = Vec::new();
        if emojis {
            let token = if prefix.is_empty() {
                prev.last().map_or("", String::as_str)
            } else {
                &prefix
            };
            if let Some(icon) = crate::neural::emoji(token) {
                items.push(icon.to_owned())
            }
        }
        if prefix.is_empty() && prev.is_empty() {
            return items;
        }
        if matches!(mode, 2 | 3) {
            if let Some(model) = self.model.as_ref().filter(|_| self.habits.enabled) {
                self.habits.rank(model, prev, &prefix, &mut items);
            }
            for i in 0..prev.len() {
                if let Some(options) = self.chat.get(&prev[i..].join(" ")) {
                    for w in options {
                        if w.starts_with(&prefix) && w != &prefix && !items.contains(w) {
                            items.push(w.clone());
                        }
                        if items.len() == 3 {
                            return items;
                        }
                    }
                    break;
                }
            }
        }
        let mut hints = Vec::<String>::new();
        let legacy = if mode == 0 { Self::table() } else { None };
        if mode != 1 {
            if let Some(t) = legacy.as_ref().or(self.table.as_ref()) {
                let prev = recent(prev, 2); // The SQLite table only has one- and two-word keys.
                for i in 0..prev.len() {
                    if let Ok(opts) = t
                        .prepare_cached("select options from suggestions where ctx=?")
                        .and_then(|mut q| {
                            q.query_row([prev[i..].join(" ")], |r| r.get::<_, String>(0))
                        })
                    {
                        for w in opts.split_whitespace() {
                            if w.starts_with(&prefix)
                                && w != prefix
                                && !hints.iter().any(|s| s == w)
                            {
                                hints.push(w.into())
                            }
                        }
                    }
                }
            }
        }
        if let Some(m) = self
            .model
            .as_ref()
            .filter(|_| matches!(mode, 1..=3) && !prev.is_empty())
        {
            let h = m.state(prev);
            let mut best = [(f32::NEG_INFINITY, 0usize); 3];
            for (id, w) in m.vocab.iter().enumerate().skip(2) {
                if !w.starts_with(&prefix) || w == &prefix {
                    continue;
                }
                let mut score = m.score(&h, id);
                if !prefix.is_empty() {
                    score += m.prefix[id] as f32 * (0.34 / 28.0);
                }
                if score + 1.25 <= best[2].0 {
                    continue;
                }
                if let Some(rank) = hints.iter().take(5).position(|v| v == w) {
                    score += [1.25, 0.85, 0.6, 0.4, 0.2][rank]
                }
                if score > best[2].0 {
                    best[2] = (score, id);
                    for j in (1..=2).rev() {
                        if best[j].0 > best[j - 1].0 {
                            best.swap(j, j - 1)
                        }
                    }
                }
            }
            for (_, id) in best {
                if id != 0 && !items.contains(&m.vocab[id]) {
                    items.push(m.vocab[id].clone())
                }
            }
        }
        for w in hints {
            if items.len() >= 3 {
                break;
            }
            if !items.contains(&w) {
                items.push(w)
            }
        }
        if !prefix.is_empty() && items.len() < 3 {
            if let Ok(mut q) = self.db.prepare_cached(
                "select w from words where w>? and w<? order by en+hi*100000 desc limit 6",
            ) {
                if let Ok(rows) = q.query_map([prefix.as_str(), &format!("{prefix}{{")], |r| {
                    r.get::<_, String>(0)
                }) {
                    for w in rows.flatten() {
                        if !items.contains(&w) {
                            items.push(w)
                        }
                    }
                }
            }
        }
        items.truncate(3);
        items
    }
    pub fn open() -> rusqlite::Result<Self> {
        let db = Connection::open_with_flags(
            "file:data/language.db?immutable=1",
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
        )?;
        db.execute_batch("ATTACH 'file:data/english_errors.db?immutable=1' AS spelling; PRAGMA cache_size=-2048; PRAGMA spelling.cache_size=-384; PRAGMA query_only=ON;")?;
        db.prepare("select w from words, spelling.errors, edits, grams limit 0")?;
        let mut known = Set::new();
        let mut hi = HashMap::new();
        for line in lines("hinglish") {
            for (i, w) in line.to_lowercase().split_whitespace().enumerate() {
                known.insert(w.into());
                if i == 0 {
                    hi.insert(w.to_string(), 30000000);
                } else {
                    hi.entry(w.to_string()).or_insert(6000000);
                }
            }
        }
        let endings = lines("endings").join(" ");
        for stem in lines("verbs").join(" ").split_whitespace() {
            for end in std::iter::once("").chain(endings.split_whitespace()) {
                let w = format!("{stem}{end}");
                known.insert(w.clone());
                hi.entry(w).or_insert(6000000);
            }
        }
        for file in ["my_words", "ignored"] {
            known.extend(
                lines(file)
                    .join(" ")
                    .to_lowercase()
                    .split_whitespace()
                    .map(str::to_owned),
            );
        }
        let pairs = |file| {
            lines(file)
                .iter()
                .filter_map(|s| s.split_once('='))
                .filter(|(_, b)| !b.trim().is_empty())
                .map(|(a, b)| (a.trim().to_lowercase(), b.trim().to_string()))
                .collect::<HashMap<_, _>>()
        };
        let fix = pairs("fixes");
        let forms = pairs("common_forms");
        let sk = known.iter().map(|w| skeleton(w)).collect();
        let phrases = lines("phrases")
            .into_iter()
            .map(|s| s.to_lowercase())
            .collect();
        let custom: Vec<_> = hi
            .keys()
            .chain(fix.values())
            .filter(|w| (2..=32).contains(&w.len()) && w.bytes().all(|c| c.is_ascii_alphabetic()))
            .take(65535)
            .map(|w| w.to_lowercase())
            .collect();
        let mut index = Vec::new();
        for (i, w) in custom.iter().enumerate() {
            for k in keys(w, if w.len() >= 5 { 2 } else { 1 }) {
                index.push((k, i as u16))
            }
        }
        index.sort_unstable();
        index.shrink_to_fit();
        Ok(Self {
            db,
            known,
            sk,
            hi,
            fix,
            forms,
            phrases,
            custom,
            index,
            counts: HashMap::new(),
            contractions: true,
            emojis: true,
            model: crate::neural::Model::load(),
            habits: Default::default(),
            chat: lines("common_context")
                .into_iter()
                .chain(lines("continuations"))
                .filter_map(|s| {
                    let (key, words) = s.split_once('=')?;
                    Some((
                        key.trim().to_lowercase(),
                        words
                            .split_whitespace()
                            .filter(|w| w.len() <= 32 && w.bytes().all(|b| b.is_ascii_lowercase()))
                            .map(str::to_string)
                            .collect(),
                    ))
                })
                .collect(),
            table: Self::table(),
        })
    }
    pub fn ignore(&mut self, w: &str, persist: bool) {
        let w = w.to_lowercase();
        self.sk.insert(skeleton(&w));
        self.known.insert(w.clone());
        if persist && w.bytes().all(|b| b.is_ascii_lowercase()) {
            if let Ok(mut f) = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open("data/ignored.txt")
            {
                let _ = writeln!(f, "{w}");
            }
        }
    }
    fn counts(&mut self, w: &str) -> Counts {
        if let Some(c) = self.counts.get(w) {
            return *c;
        }
        let v = self
            .db
            .prepare_cached("select en,hi from words where w=?")
            .and_then(|mut q| q.query_row([w], |r| Ok((r.get(0)?, r.get(1)?))))
            .unwrap_or_default();
        if self.counts.len() >= 2048 {
            self.counts.clear()
        }
        self.counts.insert(w.into(), v);
        v
    }
    fn lang(&mut self, w: &str) -> i32 {
        let (en, hi) = self.counts(w);
        (hi > 0 || self.hi.contains_key(w)) as i32 - (en > 0) as i32
    }
    fn boost(&self, prev: &[String], w: &str) -> f64 {
        let mut best = 0.0f64;
        for i in 0..prev.len() {
            let g = format!("{} {w}", prev[i..].join(" "));
            if self.phrases.contains(&g) {
                return if prev.len() - i >= 2 { 6. } else { 3.5 };
            }
            // Longer editable continuations can settle ambiguous spellings too.
            if prev.len() - i > 2 {
                if let Some(rank) = self
                    .chat
                    .get(&prev[i..].join(" "))
                    .and_then(|v| v.iter().position(|a| a == w))
                {
                    return (6.0 - rank as f64 * 0.8).max(1.);
                }
                continue;
            }
            let v: f64 = self
                .db
                .prepare_cached("select boost from grams where g=?")
                .and_then(|mut q| q.query_row([g], |r| r.get(0)))
                .unwrap_or_default();
            best = best.max(v)
        }
        best * 1.25
    }
    fn candidates(&self, w: &str, l: usize) -> Vec<(String, usize, u16)> {
        let mut words = Set::new();
        if let Ok(mut q) = self
            .db
            .prepare_cached("select targets from edits where k=?")
        {
            for k in keys(w, l) {
                let i = self.index.partition_point(|a| a.0 < k);
                for &(h, id) in &self.index[i..] {
                    if h != k {
                        break;
                    }
                    words.insert(self.custom[id as usize].clone());
                }
                if let Ok(row) = q.query_row([k], |r| r.get::<_, String>(0)) {
                    words.extend(row.split_whitespace().map(str::to_owned))
                }
            }
        }
        words
            .into_iter()
            .filter_map(|c| {
                let (n, p) = cost(w, &c, l)?;
                (n > 0).then_some((c, n, p))
            })
            .collect()
    }
    pub fn correct(&mut self, word: &str, prev: &[String], start: bool) -> Option<String> {
        if word.is_empty()
            || word.len() > 32
            || !word.bytes().all(|c| c.is_ascii_alphabetic())
            || word[1..].bytes().any(|c| c.is_ascii_uppercase())
        {
            return None;
        }
        let prev = recent(prev, HISTORY);
        let title = word.as_bytes()[0].is_ascii_uppercase();
        let w = word.to_ascii_lowercase();
        if self.known.contains(&w) {
            return None;
        }
        let mut v = if let Some(v) = self.fix.get(&w) {
            v.clone()
        } else if title && !start {
            return None;
        } else if let Some(v) = self.forms.get(&w) {
            v.clone()
        } else {
            self.pick(&w, prev, title)?
        };
        if !self.contractions && v.contains('\'') {
            return None;
        }
        if title {
            if let Some(first) = v.get_mut(..1) {
                first.make_ascii_uppercase()
            }
        }
        Some(v)
    }
    fn pick(&mut self, w: &str, prev: &[String], title: bool) -> Option<String> {
        let len = w.len();
        if len < 3 || self.sk.contains(&skeleton(w)) {
            return None;
        }
        let (base, hi0) = self.counts(w);
        if hi0 > 0 {
            return None;
        }
        // Rare English headwords sometimes mask missing letters. Require a strong
        // contextual alternative, and never change a known personal or mixed form.
        if base > 0 {
            if len < 5
                || base > 500000
                || title
                || prev.is_empty()
                || self.boost(prev, w) > 0.
                || self.lang(prev.last()?) >= 0
            {
                return None;
            }
            let mut opts = vec![];
            for (c, _, pen) in self.candidates(w, 1) {
                if c.starts_with(&w[..1])
                    && (pen == 6 || c.len() == len + 1)
                    && self.counts(&c).0 > base * 50
                    && self.boost(prev, &c) >= 0.7
                {
                    opts.push(c)
                }
            }
            return if opts.len() == 1 { opts.pop() } else { None };
        }
        if w.as_bytes()
            .windows(3)
            .any(|t| t[0] == t[1] && t[1] == t[2])
        {
            let mut opts = Set::new();
            for n in 1..=2 {
                let mut v = String::new();
                let mut s = w;
                while !s.is_empty() {
                    let c = s.as_bytes()[0];
                    let k = s.bytes().take_while(|&x| x == c).count();
                    v.push_str(
                        &s[..if k >= 3 && !b"aeiou".contains(&c) {
                            n
                        } else {
                            k
                        }],
                    );
                    s = &s[k..];
                }
                if v != w && self.counts(&v).0 >= 1000000 {
                    opts.insert(v);
                }
            }
            return if opts.len() == 1 {
                opts.into_iter().next()
            } else {
                None
            };
        }
        let protected = self
            .db
            .prepare_cached("select 1 from protect where w=?")
            .ok()?
            .exists([w])
            .ok()?;
        // Language switching can happen mid-sentence. Use only the nearest two words
        // for language safety gates, and all five for phrase and model scores.
        let ctx = recent(prev, 2).iter().map(|s| self.lang(s)).sum::<i32>();
        let look = hindi(w);
        let error = self
            .db
            .prepare_cached("select fixed from spelling.errors where typed=?")
            .ok()?
            .query_row([w], |r| r.get::<_, String>(0))
            .optional()
            .ok()?;
        let first = |c: &str| c.as_bytes().first() == w.as_bytes().first();
        if let Some(t) = error {
            let en = self.counts(&t).0;
            if (len > 4 || (en >= 30000000 && ctx <= 0))
                && (!protected
                    || (len >= 5 && ctx <= 0 && !look)
                    || (len == 4 && cost(w, &t, 1) == Some((1, 6))))
                && (ctx <= 0 || (first(&t) && en > 0 && !look))
                && (en > 0 || len >= 6)
            {
                if cost(w, &t, 1).is_none() {
                    let mut swaps = self.candidates(w, 1);
                    swaps.sort();
                    for (c, _, p) in swaps {
                        if p == 6 && self.counts(&c).0 > 1000000 {
                            return Some(c);
                        }
                    }
                }
                return Some(t);
            }
        }
        let mut scores = vec![];
        let state = self
            .model
            .as_ref()
            .filter(|_| !prev.is_empty())
            .map(|m| m.state(prev));
        for (c, n, p) in self.candidates(w, if len >= 7 { 2 } else { 1 }) {
            let (en, hi) = self.counts(&c);
            let freq = en
                .max(*self.hi.get(&c).unwrap_or(&0))
                .max(if hi > 0 {
                    60000000.min(3000000 + hi * 500000)
                } else {
                    0
                })
                .clamp(300000, 900000000);
            let mut score =
                0.48 * (freq as f64 / 300000.).ln() - p as f64 / 100. - 1.65 * (n - 1) as f64;
            if n == 1 && p == 6 && len >= 4 {
                score += 1.15
            }
            if n == 1
                && en > 0
                && c.len() == len + 1
                && c.as_bytes()
                    .windows(2)
                    .enumerate()
                    .any(|(i, p)| p[0] == p[1] && c[..i] == w[..i] && c[i + 1..] == w[i..])
            {
                score += 1.25
            } else if n == 1 && p == 10 && en > 0 {
                score += 0.75
            }
            if !first(&c) {
                score -= 0.16
            }
            let lang = self.lang(&c);
            let boost = self.boost(prev, &c);
            score += lang as f64 * 0.35 * (ctx + look as i32) as f64 + boost;
            if lang < 0 && ctx <= 0 && !look && n == 1 {
                score += 0.32
            }
            if !protected && len >= 4 && n == 1 && first(&c) {
                if let (Some(m), Some(h)) = (&self.model, &state) {
                    score += m.evidence(h, &c);
                }
            }
            if !protected && n == 1 && first(&c) {
                if let Some(key) = self.choice(prev, &c) {
                    score += self.habits.adjustment(key);
                }
            }
            scores.push((score, c, n, p, boost, lang, en, hi));
        }
        scores.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        let &(top, ref c, n, p, boost, lang, en, hi) = scores.first()?;
        let gap = top - scores.get(1).map_or(-100., |s| s.0);
        let swap = len >= 4 && n == 1 && p == 6;
        let english = en >= 3000000 && ctx <= 0 && !look && n == 1 && len >= 4 && lang < 0;
        let missing = english && c.len() == len + 1 && first(c) && (len >= 5 || en > 50000000);
        // A unique long transposition is strong evidence even across language boundaries.
        let clear_swap =
            swap && len >= 5 && gap >= 1.0 && (en >= 1000000 && ctx < 0 || hi >= 3 && ctx > 0);
        let vowel_drop = c.len() == len + 1
            && (0..=len).any(|j| {
                b"aeiou".contains(&c.as_bytes()[j]) && c[..j] == w[..j] && c[j + 1..] == w[j..]
            });
        if n == 1 && len >= 4 && first(c) && !title && gap >= 0.65 && top > 1.8 {
            if ctx > 0
                && lang > 0
                && (hi >= 4 || self.hi.get(c) == Some(&30000000))
                && (swap || vowel_drop)
                && (!protected || boost > 0. || hi >= 15)
            {
                return Some(c.clone());
            }
            if ctx < 0
                && english
                && en >= 10000000
                && (!protected || boost > 0.)
                && (boost >= 0.5 || vowel_drop && gap >= 1.)
            {
                return Some(c.clone());
            }
        }
        if ctx > 0 && lang < 0 && boost == 0. && len <= 4 && !swap {
            return None;
        }
        if protected
            && !(swap && top >= 3.3 && lang >= 0 || missing || english && swap || clear_swap)
            && (n != 1 || boost < 1.75)
        {
            return None;
        }
        let near = english && p <= 40;
        if len <= 4 && !swap && !near && c.len() == len && boost < 1.75 {
            return None;
        }
        if boost == 0. && !swap {
            if !first(c)
                || n == 2 && len < 8
                || w.ends_with("ey") && c.ends_with('e')
                || len <= 5 && c.len() == len && !near
            {
                return None;
            }
        }
        let (mut min, mut margin): (f64, f64) = if len <= 4 {
            if len == 3 && boost < 1. {
                return None;
            }
            (1.7, 1.12)
        } else if n == 1 {
            (0.85, 0.68)
        } else {
            (-0.25, 0.95)
        };
        if self.hi.contains_key(c) && hi + en == 0 && boost == 0. && self.hi[c] < 30000000 && !swap
        {
            return None;
        }
        if !swap && boost == 0. && lang == 1 && n == 1 {
            min = min.max(1.7)
        }
        if near && !swap && boost == 0. {
            margin = margin.max(1.)
        }
        if english && len >= 5 && (swap || boost >= 1. || ctx < 0 && n == 1 && c.len() == len + 1) {
            margin = margin.min(0.48)
        }
        if english
            && len >= 6
            && n == 1
            && first(c)
            && c.len() == len + 1
            && en >= 5000000
            && !protected
        {
            min = min.min(0.55);
            margin = margin.min(0.50)
        }
        if title {
            margin += 0.3;
            min += 0.45
        }
        if clear_swap || top >= min && gap >= margin {
            Some(c.clone())
        } else {
            None
        }
    }
}
