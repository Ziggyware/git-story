use crate::util::*;
use std::{collections::HashMap, fs, path::Path, time::{SystemTime, UNIX_EPOCH}};

struct C<'a> { d: &'a str, w: &'a str, s: &'a str, n: usize, t: i64 }
type F<'a> = (&'a str, &'a str, u32); // first added, last touched, edits

pub fn story(root: &Path, p: &Path) -> String {
    let rel = p.strip_prefix(root).unwrap_or(p);
    let name = if rel.as_os_str().is_empty() {
        root.file_name().map_or(".".into(), |n| n.to_string_lossy().into_owned())
    } else { rel.display().to_string() };
    let none = || format!("## {name}\nNo commits.\n");
    let Some(log) = git(p, &["log", "--reverse", "--no-merges", "--no-show-signature", "-M", "--name-status", "--date=short", "--format=@%x1f%ad%x1f%an%x1f%s"]) else { return none() };
    let mut cs: Vec<C> = vec![];
    let mut live: HashMap<&str, F> = HashMap::new();
    let (mut add, mut del, mut mv) = (0, 0, 0);
    for l in log.lines() {
        if let Some(h) = l.strip_prefix("@\x1f") {
            let mut f = h.splitn(3, '\x1f');
            if let (Some(d), Some(w), Some(s)) = (f.next(), f.next(), f.next()) { cs.push(C { d, w, s, n: 0, t: days(d) }); }
        } else if let Some(c) = cs.last_mut().filter(|_| !l.is_empty()) {
            c.n += 1;
            let dt = c.d;
            let mut f = l.split('\t');
            let (st, Some(a)) = (f.next().unwrap_or(""), f.next()) else { continue };
            match (st.as_bytes().first(), f.next()) {
                (Some(b'A'), _) => { add += 1; live.insert(a, (dt, dt, 1)); }
                (Some(b'D'), _) => { del += 1; live.remove(a); }
                (Some(b'R'), Some(b)) => {
                    mv += 1;
                    let mut v = live.remove(a).unwrap_or((dt, dt, 0));
                    v.1 = dt; v.2 += 1;
                    live.insert(b, v);
                }
                _ => match live.get_mut(a) { Some(e) => { e.1 = dt; e.2 += 1; } None => { live.insert(a, (dt, dt, 1)); } },
            }
        }
    }
    if cs.is_empty() { return none(); }
    let (lo, hi) = (cs.iter().map(|c| c.d).min().unwrap(), cs.iter().map(|c| c.d).max().unwrap());
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs() as i64 / 86400);
    let (mut au, mut mo, mut ex) = (HashMap::new(), HashMap::new(), HashMap::new());
    for c in &cs { *au.entry(c.w).or_insert(0) += 1; *mo.entry(&c.d[..7]).or_insert(0) += 1; }
    for k in live.keys() { if let Some(e) = Path::new(k).extension().and_then(|e| e.to_str()) { *ex.entry(e).or_insert(0) += 1; } }
    let n_au = au.len();
    let url = git(p, &["remote", "get-url", "origin"]).map_or("no origin".into(), |u| clean(&u));
    let about = ["README.md", "README", "readme.md"].iter().find_map(|n| fs::read_to_string(p.join(n)).ok())
        .and_then(|t| t.lines().map(str::trim).find(|l| l.chars().next().is_some_and(|c| c.is_alphanumeric())).map(|l| format!("\n> {}", l.chars().take(160).collect::<String>())))
        .unwrap_or_default();
    let mut eras = vec![];
    let mut s = 0;
    for i in 1..=cs.len() {
        if i == cs.len() || cs[i].t - cs[i - 1].t >= 30 { eras.push((s, i - 1)); s = i; }
    }
    let ne = eras.len();
    let era_lines: String = eras.iter().skip(ne.saturating_sub(12)).map(|&(a, b)| {
        let r = &cs[a..=b];
        let (x, y) = (r.iter().map(|c| c.d).min().unwrap(), r.iter().map(|c| c.d).max().unwrap());
        format!("- {x} → {y} ({}d): {} commits, {} file changes; “{}” … “{}”\n", days(y) - days(x), r.len(), r.iter().map(|c| c.n).sum::<usize>(), r[0].s, r[r.len() - 1].s)
    }).collect();
    let mut fl: Vec<_> = live.iter().collect();
    fl.sort_by(|a, b| b.1.2.cmp(&a.1.2).then(a.0.cmp(b.0)));
    let hot: String = fl.iter().take(5).map(|(k, v)| format!("- `{k}`: added {}, last touched {}, {} edits\n", v.0, v.1, v.2)).collect();
    fl.sort_by(|a, b| a.1.0.cmp(b.1.0).then(a.0.cmp(b.0)));
    let old = fl.iter().take(3).map(|(k, v)| format!("`{k}` ({})", v.0)).collect::<Vec<_>>().join(", ");
    let mut big: Vec<_> = cs.iter().collect();
    big.sort_by(|a, b| b.n.cmp(&a.n).then(a.d.cmp(b.d)));
    let big = big.iter().take(3).map(|c| format!("{} “{}” ({} files)", c.d, c.s, c.n)).collect::<Vec<_>>().join("; ");
    format!("## {name}\n{}{about}\n\n{} commits by {n_au} author(s) ({}) between {lo} and {hi}: {} days; last commit {} days ago. Opened with “{}” by {}. Busiest month {}. {add} files added, {del} deleted, {mv} renamed, {} live; main types: {}. Largest changes: {big}.\n\n**Eras** ({ne}, split at ≥30-day silences)\n{era_lines}\n**Most edited files**\n{hot}\n**Oldest surviving:** {old}\n",
        url, cs.len(), top(au, 3), days(hi) - days(lo), now - days(hi), cs[0].s, cs[0].w, top(mo, 1), live.len(), top(ex, 3))
}