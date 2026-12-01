mod util;
use std::{collections::HashMap, fs, path::Path, process::Command, time::{SystemTime, UNIX_EPOCH}};
use util::*;

type F = (String, String, u32); // first added, last touched, edits

fn story(root: &Path, d: &Path) -> String {
    let rel = d.strip_prefix(root).unwrap_or(d);
    let name = if rel.as_os_str().is_empty() {
        root.file_name().map_or(".".into(), |n| n.to_string_lossy().into_owned())
    } else { rel.display().to_string() };
    let none = || format!("## {name}\nNo commits.\n");
    let Some(log) = git(d, &["log", "--reverse", "--no-merges", "-M", "--name-status", "--date=short", "--format=@%x1f%ad%x1f%an%x1f%s"]) else { return none() };
    let mut cs: Vec<(String, String, String, usize)> = vec![];
    let mut live: HashMap<String, F> = HashMap::new();
    let (mut add, mut del, mut mv) = (0, 0, 0);
    for l in log.lines() {
        if let Some(h) = l.strip_prefix("@\x1f") {
            let f: Vec<&str> = h.splitn(3, '\x1f').collect();
            if f.len() == 3 { cs.push((f[0].into(), f[1].into(), f[2].into(), 0)); }
        } else if !l.is_empty() {
            let Some(c) = cs.last_mut() else { continue };
            c.3 += 1;
            let (dt, f) = (c.0.clone(), l.split('\t').collect::<Vec<_>>());
            if f.len() < 2 { continue; }
            match f[0].bytes().next() {
                Some(b'A') => { add += 1; live.insert(f[1].into(), (dt.clone(), dt, 1)); }
                Some(b'D') => { del += 1; live.remove(f[1]); }
                Some(b'R') if f.len() > 2 => {
                    mv += 1;
                    let mut v = live.remove(f[1]).unwrap_or((dt.clone(), dt.clone(), 0));
                    v.1 = dt; v.2 += 1;
                    live.insert(f[2].into(), v);
                }
                _ => { let e = live.entry(f[1].into()).or_insert((dt.clone(), dt.clone(), 0)); e.1 = dt; e.2 += 1; }
            }
        }
    }
    if cs.is_empty() { return none(); }
    let (lo, hi) = (cs.iter().map(|c| &c.0).min().unwrap(), cs.iter().map(|c| &c.0).max().unwrap());
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs() as i64 / 86400);
    let (mut au, mut mo, mut ex) = (HashMap::new(), HashMap::new(), HashMap::new());
    for c in &cs { *au.entry(c.1.clone()).or_insert(0) += 1; *mo.entry(c.0[..7].to_string()).or_insert(0) += 1; }
    for k in live.keys() { if let Some(e) = Path::new(k).extension() { *ex.entry(e.to_string_lossy().into_owned()).or_insert(0) += 1; } }
    let n_au = au.len();
    let url = git(d, &["remote", "get-url", "origin"]).map_or("no origin".into(), |u| clean(&u));
    let about = ["README.md", "README", "readme.md"].iter().find_map(|n| fs::read_to_string(d.join(n)).ok())
        .and_then(|t| t.lines().map(str::trim).find(|l| l.chars().next().is_some_and(|c| c.is_alphanumeric())).map(|l| format!("\n> {}", l.chars().take(160).collect::<String>())))
        .unwrap_or_default();
    let mut eras = vec![];
    let mut s = 0;
    for i in 1..=cs.len() {
        if i == cs.len() || days(&cs[i].0) - days(&cs[i - 1].0) >= 30 { eras.push((s, i - 1)); s = i; }
    }
    let ne = eras.len();
    let era_lines: String = eras.iter().skip(ne.saturating_sub(12)).map(|&(a, b)| {
        let r = &cs[a..=b];
        let (x, y) = (r.iter().map(|c| &c.0).min().unwrap(), r.iter().map(|c| &c.0).max().unwrap());
        format!("- {x} → {y} ({}d): {} commits, {} file changes; “{}” … “{}”\n", days(y) - days(x), r.len(), r.iter().map(|c| c.3).sum::<usize>(), r[0].2, r[r.len() - 1].2)
    }).collect();
    let mut fl: Vec<_> = live.iter().collect();
    fl.sort_by(|a, b| b.1.2.cmp(&a.1.2).then(a.0.cmp(b.0)));
    let hot: String = fl.iter().take(5).map(|(k, v)| format!("- `{k}`: added {}, last touched {}, {} edits\n", v.0, v.1, v.2)).collect();
    fl.sort_by(|a, b| a.1.0.cmp(&b.1.0).then(a.0.cmp(b.0)));
    let old = fl.iter().take(3).map(|(k, v)| format!("`{k}` ({})", v.0)).collect::<Vec<_>>().join(", ");
    let mut big: Vec<_> = cs.iter().collect();
    big.sort_by(|a, b| b.3.cmp(&a.3).then(a.0.cmp(&b.0)));
    let big = big.iter().take(3).map(|c| format!("{} “{}” ({} files)", c.0, c.2, c.3)).collect::<Vec<_>>().join("; ");
    format!("## {name}\n{}{about}\n\n{} commits by {n_au} author(s) ({}) between {lo} and {hi}: {} days; last commit {} days ago. Opened with “{}” by {}. Busiest month {}. {add} files added, {del} deleted, {mv} renamed, {} live; main types: {}. Largest changes: {big}.\n\n**Eras** ({ne}, split at ≥30-day silences)\n{era_lines}\n**Most edited files**\n{hot}\n**Oldest surviving:** {old}\n",
        url, cs.len(), top(au, 3), days(hi) - days(lo), now - days(hi), cs[0].2, cs[0].1, top(mo, 1), live.len(), top(ex, 3))
}

fn main() {
    if Command::new("git").arg("--version").output().is_err() { eprintln!("git not found in PATH"); std::process::exit(1); }
    let root = std::env::current_dir().expect("cwd");
    let mut repos = vec![];
    walk(&root, &mut repos);
    if repos.is_empty() { eprintln!("no git repositories under {}", root.display()); std::process::exit(1); }
    println!("# {} repositories under {}\n", repos.len(), root.display());
    for r in &repos { println!("{}", story(&root, r)); }
}