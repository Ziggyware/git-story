mod story;
mod util;
use std::{io::Write, process::{exit, Command}, sync::atomic::{AtomicUsize, Ordering::Relaxed}, thread};
use util::*;

fn main() {
    let clipf = match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => false,
        [a] if a == "--clip" => true,
        _ => { eprintln!("usage: gitstory [--clip]"); exit(2) }
    };
    if Command::new("git").arg("--version").output().is_err() { eprintln!("git not found in PATH"); exit(1); }
    let root = std::env::current_dir().expect("cwd");
    let mut repos = vec![];
    walk(&root, &mut repos);
    if repos.is_empty() { eprintln!("no git repositories under {}", root.display()); exit(1); }
    let next = AtomicUsize::new(0);
    let worker = || {
        let mut v = vec![];
        loop {
            let i = next.fetch_add(1, Relaxed);
            let Some(r) = repos.get(i) else { break v };
            v.push((i, story::story(&root, r)));
        }
    };
    let n = thread::available_parallelism().map_or(4, |n| n.get()).min(repos.len());
    let mut out: Vec<(usize, String)> = thread::scope(|s| {
        let hs: Vec<_> = (0..n).map(|_| s.spawn(worker)).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    out.sort_unstable_by_key(|x| x.0);
    let mut o = format!("# {} repositories under {}\n\n", repos.len(), root.display());
    for (_, s) in &out { o += s; o.push('\n'); }
    if clipf {
        match clip(&o) {
            Ok(()) => eprintln!("{} repositories, {} bytes → clipboard", repos.len(), o.len()),
            Err(e) => { eprintln!("clipboard: {e}"); exit(1); }
        }
    } else {
        let _ = std::io::stdout().lock().write_all(o.as_bytes());
    }
}