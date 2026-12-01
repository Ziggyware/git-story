use std::{collections::HashMap, fs, io::{self, Write}, path::{Path, PathBuf}, process::{Command, Stdio}};

pub fn git(d: &Path, a: &[&str]) -> Option<String> {
    let o = Command::new("git").arg("-C").arg(d).args(["-c", "core.quotepath=false"]).args(a).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

// Stops at repo roots: submodules belong to the parent; `.git` may be a file (worktree).
pub fn walk(d: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(d) else { return };
    let mut dirs = vec![];
    for e in rd.flatten() {
        let n = e.file_name();
        if n == ".git" { out.push(d.to_path_buf()); return; }
        if e.file_type().is_ok_and(|t| t.is_dir()) && !matches!(n.to_str(), Some("node_modules" | "target")) { dirs.push(e.path()); }
    }
    dirs.sort();
    for p in dirs { walk(&p, out); }
}

// Days since 1970-01-01 from YYYY-MM-DD (Hinnant civil-from-days inverse).
pub fn days(s: &str) -> i64 {
    let p: Vec<i64> = s.split('-').map(|x| x.parse().unwrap_or(1)).collect();
    let y = p[0] - (p[1] <= 2) as i64;
    let (era, m) = (y.div_euclid(400), p[1]);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + p[2] - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

pub fn top(m: HashMap<&str, usize>, n: usize) -> String {
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    v.iter().take(n).map(|(k, c)| format!("{k} ({c})")).collect::<Vec<_>>().join(", ")
}

// Normalizes scp-style GitHub remotes and strips userinfo so tokens never reach output.
pub fn clean(u: &str) -> String {
    let u = u.trim().replace("git@github.com:", "https://github.com/");
    let u = u.trim_end_matches(".git");
    match u.split_once("://") {
        Some((s, r)) => {
            let (a, p) = r.split_once('/').unwrap_or((r, ""));
            format!("{s}://{}/{p}", a.rsplit('@').next().unwrap_or(a))
        }
        None => u.into(),
    }
}

// clip.exe reads UTF-16LE only with a BOM; the others take UTF-8.
pub fn clip(s: &str) -> io::Result<()> {
    let (p, a): (&str, &[&str]) = if cfg!(windows) { ("clip", &[]) }
        else if cfg!(target_os = "macos") { ("pbcopy", &[]) }
        else if std::env::var_os("WAYLAND_DISPLAY").is_some() { ("wl-copy", &[]) }
        else { ("xclip", &["-selection", "clipboard"]) };
    let data: Vec<u8> = if cfg!(windows) {
        [0xFF, 0xFE].into_iter().chain(s.encode_utf16().flat_map(u16::to_le_bytes)).collect()
    } else { s.as_bytes().to_vec() };
    let mut c = Command::new(p).args(a).stdin(Stdio::piped()).spawn()?;
    c.stdin.take().unwrap().write_all(&data)?;
    if c.wait()?.success() { Ok(()) } else { Err(io::Error::other(format!("{p} failed"))) }
}