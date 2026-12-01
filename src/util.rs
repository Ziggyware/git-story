use std::{collections::HashMap, path::{Path, PathBuf}, process::Command, fs};

pub fn git(d: &Path, a: &[&str]) -> Option<String> {
    let o = Command::new("git").arg("-C").arg(d).args(["-c", "core.quotepath=false"]).args(a).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

pub fn walk(d: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(d) else { return };
    if d.join(".git").exists() { out.push(d.to_path_buf()); }
    let mut es: Vec<_> = rd.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect();
    es.sort();
    for p in es {
        if !matches!(p.file_name().and_then(|n| n.to_str()), Some(".git" | "node_modules" | "target")) { walk(&p, out); }
    }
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

pub fn top(m: HashMap<String, usize>, n: usize) -> String {
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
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