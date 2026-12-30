#![windows_subsystem = "windows"]
mod bar;
mod engine;
mod guard;
mod habits;
mod input;
mod neural;
mod skin;
mod startup;
mod typing;
mod ui;
use engine::Engine;
use std::{io::Read, time::Instant};
#[link(name = "psapi")]
extern "system" {
    fn GetProcessMemoryInfo(p: isize, data: *mut usize, size: u32) -> i32;
}
fn bench() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    let start = Instant::now();
    let mut e = Engine::open().unwrap();
    let ms = start.elapsed().as_secs_f64() * 1000.;
    let mut results = Vec::new();
    for row in s.lines() {
        let mut fields = row.split('\t');
        fields.next();
        let prev: Vec<String> = fields
            .next()
            .unwrap()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let w = fields.next().unwrap();
        let t = Instant::now();
        let v = e.correct(w, &prev, prev.is_empty());
        results.push((t.elapsed().as_nanos(), v.unwrap_or_else(|| w.into())))
    }
    let mut mem = [0usize; 9];
    unsafe { assert_ne!(GetProcessMemoryInfo(-1, mem.as_mut_ptr(), 72), 0) }
    println!("{ms} {} {}", mem[2], mem[1]);
    for (t, v) in results {
        println!("{t} {v}")
    }
}
fn evaluate() {
    let mut s = String::new();
    std::io::stdin().read_to_string(&mut s).unwrap();
    let mode = std::env::args().nth(2).unwrap().parse::<u8>().unwrap();
    let mut e = Engine::open().unwrap();
    if mode == 0 || mode == 4 {
        e.model = None
    } else {
        assert!(e.model.is_some())
    }
    let mut times = Vec::new();
    let (mut hit, mut first, mut shown) = (0, 0, 0);
    for row in s.lines() {
        let mut fields = row.split('\t');
        let prev = fields
            .next()
            .unwrap()
            .split_whitespace()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let pre = fields.next().unwrap();
        let word = fields.next().unwrap();
        let t = Instant::now();
        let items = e.predict(&prev, pre, mode, mode == 3);
        times.push(t.elapsed().as_nanos());
        shown += usize::from(!items.is_empty());
        hit += usize::from(items.iter().any(|w| w == word));
        first += usize::from(items.first().is_some_and(|w| w == word));
    }
    let mut mem = [0usize; 10];
    unsafe { assert_ne!(GetProcessMemoryInfo(-1, mem.as_mut_ptr(), 80), 0) }
    times.sort_unstable();
    let n = times.len();
    println!(
        "{n} {shown} {first} {hit} {} {} {} {} {}",
        times.iter().sum::<u128>() / n as u128,
        times[n / 2],
        times[n * 95 / 100],
        mem[2],
        mem[9]
    );
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--evaluate") {
        evaluate();
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--bench") {
        bench();
        return;
    }
    unsafe { ui::run() }
}
#[test]
fn examples() {
    let mut e = Engine::open().unwrap();
    for line in [
        "teh the",
        "Helo Hello",
        "helllo hello",
        "langauge language",
        "speling spelling",
        "wrld world",
        "whre where",
        "problm problem",
        "realy really",
        "cna can",
        "youre you're",
        "mispelled misspelled",
        "undesrtand understand",
        "comuniction communication",
        "envrionmnt environment",
        "kaies kaise",
        "shukiryaa shukriya",
        "i thnk think",
        "want to thnk thank",
        "hum karnge karenge",
        "please snd send",
        "let me thnk think",
        "aap kaise hian hain",
        "mujhe pareshnai pareshani",
        "kya dikakt dikkat",
        "kal meetng meeting",
    ] {
        let mut a: Vec<_> = line.split_whitespace().map(str::to_owned).collect();
        let want = a.pop();
        let w = a.pop().unwrap();
        assert_eq!(e.correct(&w, &a, a.is_empty()), want, "{line}")
    }
    for w in "nhi rhe hai bhai pls ghar bruh yaar kya hain ho main nahiii bohot karunga kiya bheekh kartey milney sooo thnk".split_whitespace(){assert_eq!(e.correct(w,&[],true),None,"{w}")}
}
