// Compact next-word network. Dimensions and matrix order match neural.py.
use std::{
    fs,
    io::{BufRead, Cursor, Read},
};
struct Matrix {
    scale: Vec<f32>,
    bytes: Vec<u8>,
}
pub struct Model {
    pub checksum: u32,
    pub vocab: Vec<String>,
    order: Vec<u16>,
    pub prefix: Vec<u8>,
    embed: Matrix,
    hidden: Matrix,
    history: Option<Matrix>,
    bias: Vec<f32>,
    out: Matrix,
    prior: Vec<f32>,
}
fn floats(c: &mut Cursor<Vec<u8>>, n: usize) -> Option<Vec<f32>> {
    let mut bytes = vec![0; 4 * n];
    c.read_exact(&mut bytes).ok()?;
    let v: Vec<_> = bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect();
    v.iter().all(|f| f.is_finite()).then_some(v)
}
fn matrix(c: &mut Cursor<Vec<u8>>, rows: usize, cols: usize) -> Option<Matrix> {
    let scale = floats(c, rows)?;
    let mut bytes = vec![0; rows * cols];
    c.read_exact(&mut bytes).ok()?;
    Some(Matrix { scale, bytes })
}
impl Model {
    pub fn load() -> Option<Self> {
        let mut c = Cursor::new(fs::read("data/swar.nn").ok()?);
        let mut head = [0; 8];
        c.read_exact(&mut head).ok()?;
        if &head[..4] != b"SWR1" {
            return None;
        }
        let n = u32::from_le_bytes(head[4..].try_into().ok()?) as usize;
        if !(3..=4096).contains(&n) {
            return None;
        }
        let mut vocab = Vec::with_capacity(n);
        for i in 0..n {
            let mut b = Vec::new();
            c.read_until(0, &mut b).ok()?;
            if b.pop() != Some(0)
                || b.is_empty()
                || b.len() > 24
                || i >= 2 && !b.iter().all(u8::is_ascii_lowercase)
            {
                return None;
            }
            vocab.push(String::from_utf8(b).ok()?)
        }
        let weights = fs::read("data/prefix.bin").unwrap_or_default();
        let prefix = if weights.len() == n + 4
            && weights[..4] == crc32fast::hash(c.get_ref()).to_le_bytes()
        {
            weights[4..].to_vec()
        } else {
            vec![0; n]
        };
        let history = fs::read("data/context.bin").ok().and_then(|bytes| {
            if bytes.len() != 2440
                || &bytes[..4] != b"CTX5"
                || bytes[4..8] != crc32fast::hash(c.get_ref()).to_le_bytes()
            {
                return None;
            }
            let mut reader = Cursor::new(bytes);
            reader.set_position(8);
            matrix(&mut reader, 32, 72)
        });
        let mut order = (0..n as u16).collect::<Vec<_>>();
        order.sort_unstable_by_key(|&id| &vocab[id as usize]);
        Some(Self {
            checksum: crc32fast::hash(c.get_ref()),
            order,
            history,
            prefix,
            vocab,
            embed: matrix(&mut c, n, 24)?,
            hidden: matrix(&mut c, 32, 48)?,
            bias: floats(&mut c, 32)?,
            out: matrix(&mut c, n, 32)?,
            prior: floats(&mut c, n)?,
        })
    }
    pub fn lookup(&self, w: &str) -> Option<usize> {
        let i = self
            .order
            .binary_search_by(|&id| self.vocab[id as usize].as_str().cmp(w))
            .ok()?;
        Some(self.order[i] as usize)
    }
    fn id(&self, w: Option<&String>) -> usize {
        match w {
            None => 1,
            Some(w) => self.lookup(w).unwrap_or(0),
        }
    }
    pub fn state(&self, ctx: &[String]) -> [i16; 32] {
        let mut it = ctx.iter().rev();
        let b = self.id(it.next());
        let a = self.id(it.next());
        let mut x = [0f32; 48];
        for (j, id) in [a, b].into_iter().enumerate() {
            for i in 0..24 {
                x[j * 24 + i] = self.embed.bytes[id * 24 + i] as i8 as f32 * self.embed.scale[id]
            }
        }
        let mut earlier = [0f32; 72];
        let extra = self.history.as_ref().filter(|_| ctx.len() > 2);
        if extra.is_some() {
            for (slot, w) in it.take(3).enumerate() {
                let id = self.id(Some(w));
                for i in 0..24 {
                    earlier[24 * slot + i] =
                        self.embed.bytes[id * 24 + i] as i8 as f32 * self.embed.scale[id];
                }
            }
        }
        let mut h = [0i16; 32];
        for (i, row) in self.hidden.bytes.chunks_exact(48).enumerate() {
            let mut s = 0.;
            for j in 0..48 {
                s += x[j] * row[j] as i8 as f32
            }
            let mut z = s * self.hidden.scale[i] + self.bias[i];
            if let Some(m) = extra {
                let row = &m.bytes[i * 72..i * 72 + 72];
                let mut delta = 0.;
                for j in 0..72 {
                    delta += earlier[j] * row[j] as i8 as f32;
                }
                z += delta * m.scale[i];
            }
            h[i] = (z.tanh() * 4096.).round() as i16;
        }
        h
    }
    // Bounded tie-breaker. A model score alone cannot override a protected word.
    pub fn evidence(&self, state: &[i16; 32], word: &str) -> f64 {
        let Some(id) = self.lookup(word) else {
            return 0.;
        };
        ((self.score(state, id) - self.prior[id]) as f64 * 0.065).clamp(-0.32, 0.32)
    }
    pub fn score(&self, h: &[i16; 32], id: usize) -> f32 {
        let row = &self.out.bytes[id * 32..id * 32 + 32];
        let mut s = 0i32;
        for i in 0..32 {
            s += h[i] as i32 * row[i] as i8 as i32
        }
        s as f32 * (self.out.scale[id] / 4096.) + self.prior[id]
    }
}
pub fn emoji(w: &str) -> Option<&'static str> {
    Some(match w {
        "love" | "pyaar" | "pyar" | "dil" | "heart" => "❤️",
        "happy" | "khush" | "smile" | "nice" => "😊",
        "haha" | "lol" | "hahaha" | "lmao" | "maza" => "😂",
        "thanks" | "thank" | "shukriya" | "dhanyavad" | "thx" => "🙏",
        "party" | "birthday" | "congrats" | "badhai" | "celebrate" => "🎉",
        "coffee" => "☕",
        "chai" | "tea" => "🍵",
        "ok" | "okay" | "haan" | "han" | "theek" | "done" | "sahi" => "👍",
        "goodnight" | "night" => "🌙",
        "morning" | "sun" | "subah" => "☀️",
        "sorry" | "sad" | "udas" => "😔",
        "cry" | "rona" => "😭",
        "fire" | "lit" | "aag" => "🔥",
        "hello" | "hi" | "hey" | "bye" | "hii" => "👋",
        "cool" | "mast" => "😎",
        "great" | "amazing" | "awesome" | "wah" => "🙌",
        "kiss" => "😘",
        "hug" | "jhappi" => "🤗",
        "wow" => "😍",
        "please" | "pls" => "🥺",
        "cake" => "🎂",
        "pizza" => "🍕",
        "food" | "khana" => "🍽️",
        "sleep" | "sleepy" => "😴",
        "rain" | "baarish" | "barish" => "🌧️",
        "home" | "ghar" => "🏠",
        "car" | "gaadi" => "🚗",
        "work" | "office" => "💼",
        "call" | "phone" => "📞",
        "music" | "song" | "gaana" => "🎵",
        "money" | "paisa" => "💰",
        "perfect" => "👌",
        "yes" => "✅",
        "no" => "❌",
        "think" | "hmm" => "🤔",
        "dog" => "🐶",
        "cat" => "🐱",
        "flower" => "🌸",
        "star" => "⭐",
        "rocket" => "🚀",
        "cricket" => "🏏",
        "angry" | "gussa" => "😠",
        "run" => "🏃",
        "gym" => "💪",
        "cheers" => "🥂",
        "photo" => "📸",
        _ => return None,
    })
}
