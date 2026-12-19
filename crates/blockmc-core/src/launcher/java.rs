//! Finds the Java installs already on this PC. BlockMC does not download Java:
//! if none is found, Minecraft cannot run and the player is told so directly.
use serde::Serialize;
use std::{collections::HashSet, env, io::Read, path::{Path, PathBuf}, process::{Command, Stdio}, time::Duration};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JavaInstall { pub path: String, pub version: String, pub major: u32, pub is_64bit: bool }

/// "1.8.0_392" -> 8, "17.0.2" -> 17, "25-ea" -> 25
pub fn parse_major(v: &str) -> Option<u32> {
    let mut parts = v.trim().split(['.', '_', '-', '+']);
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 { parts.next()?.parse().ok() } else { Some(first) }
}

/// Reads `java -version` output such as `openjdk version "21.0.13.1" 2026-11-17`.
pub fn parse_version_output(out: &str) -> Option<(String, bool)> {
    let line = out.lines().find(|l| l.contains("version \""))?;
    let start = line.find('"')? + 1;
    let end = start + line[start..].find('"')?;
    Some((line[start..end].to_string(), out.contains("64-Bit")))
}

fn exe() -> &'static str { if cfg!(windows) { "java.exe" } else { "java" } }

fn home() -> Option<PathBuf> { env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")).map(PathBuf::from) }

fn candidates() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = vec![];
    if let Some(h) = env::var_os("JAVA_HOME") { out.push(PathBuf::from(h).join("bin").join(exe())); }
    if let Some(p) = env::var_os("PATH") { for d in env::split_paths(&p) { out.push(d.join(exe())); } }

    // Folders whose children are Java homes.
    let mut roots: Vec<PathBuf> = vec![];
    if cfg!(target_os = "linux") {
        for r in ["/usr/lib/jvm", "/usr/lib64/jvm", "/usr/java", "/opt/java", "/opt/jdk", "/opt/jvm"] { roots.push(r.into()); }
    }
    if cfg!(target_os = "macos") {
        for r in ["/Library/Java/JavaVirtualMachines", "/opt/homebrew/opt", "/usr/local/opt"] { roots.push(r.into()); }
    }
    if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
            if let Some(pf) = env::var_os(var) {
                let pf = PathBuf::from(pf);
                for v in ["Java", "Eclipse Adoptium", "Eclipse Foundation", "AdoptOpenJDK", "Microsoft", "Zulu", "BellSoft", "Amazon Corretto", "Semeru"] { roots.push(pf.join(v)); }
            }
        }
    }
    if let Some(h) = home() {
        roots.push(h.join(".jdks"));
        roots.push(h.join(".sdkman/candidates/java"));
        roots.push(h.join("Library/Java/JavaVirtualMachines"));
        roots.push(h.join(".local/share/mise/installs/java"));
    }
    for root in roots {
        let Ok(rd) = std::fs::read_dir(&root) else { continue };
        for e in rd.flatten() {
            let home = e.path();
            out.push(home.join("bin").join(exe()));
            out.push(home.join("Contents/Home/bin").join(exe()));
        }
    }
    out
}

fn probe(path: &Path) -> Option<JavaInstall> {
    let mut cmd = Command::new(path);
    cmd.arg("-version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; cmd.creation_flags(0x0800_0000); }
    let mut child = cmd.spawn().ok()?;
    let mut stderr = child.stderr.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || { let mut s = String::new(); let _ = stderr.read_to_string(&mut s); let _ = tx.send(s); });
    let out = match rx.recv_timeout(Duration::from_secs(6)) {
        Ok(s) => { let _ = child.wait(); s }
        Err(_) => { let _ = child.kill(); let _ = child.wait(); return None }
    };
    let (version, is_64bit) = parse_version_output(&out)?;
    Some(JavaInstall { path: path.to_string_lossy().into_owned(), major: parse_major(&version)?, version, is_64bit })
}

/// Checks one specific Java executable chosen by the player.
pub fn probe_path(path: &str) -> Option<JavaInstall> { probe(Path::new(path)) }

/// Looks in JAVA_HOME, PATH and the usual install folders. Newest version first.
pub fn scan() -> Vec<JavaInstall> {
    let mut seen = HashSet::new();
    let mut found = vec![];
    for c in candidates() {
        let Ok(real) = std::fs::canonicalize(&c) else { continue };
        if !seen.insert(real.clone()) { continue }
        if let Some(j) = probe(&real) { found.push(j); }
    }
    found.sort_by(|a, b| b.major.cmp(&a.major).then(a.path.cmp(&b.path)));
    found
}

/// The oldest 64-bit Java that is new enough for the game.
pub fn pick(installs: &[JavaInstall], required: u32) -> Option<&JavaInstall> {
    installs.iter().filter(|j| j.is_64bit && j.major >= required).min_by_key(|j| j.major)
}

/// Plain-language explanation shown to the player when the game cannot start.
pub fn missing_message(required: u32, found: &[JavaInstall]) -> String {
    if found.is_empty() {
        format!("No Java was found on this PC. Minecraft can't run without Java. Install Java {required} or newer (for example from adoptium.net), then press Rescan.")
    } else {
        let have = found.iter().map(|j| format!("Java {}", j.major)).collect::<Vec<_>>().join(", ");
        format!("This version of Minecraft needs Java {required} or newer, but only {have} was found on this PC. Install Java {required} (for example from adoptium.net), then press Rescan.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn j(major: u32, is_64bit: bool) -> JavaInstall { JavaInstall { path: format!("/j{major}"), version: major.to_string(), major, is_64bit } }

    #[test]
    fn parses_versions() {
        for (v, m) in [("1.8.0_392", 8), ("17.0.2", 17), ("21", 21), ("25-ea", 25), ("21.0.13.1", 21)] { assert_eq!(parse_major(v), Some(m), "{v}"); }
        assert_eq!(parse_major("nonsense"), None);
    }
    #[test]
    fn parses_java_version_output() {
        let out = "openjdk version \"21.0.13.1\" 2026-11-17\nOpenJDK Runtime Environment (build 21.0.13.1+2)\nOpenJDK 64-Bit Server VM (build 21.0.13.1+2, mixed mode)";
        assert_eq!(parse_version_output(out), Some(("21.0.13.1".into(), true)));
        assert_eq!(parse_version_output("The operation couldn't be completed. Unable to locate a Java Runtime."), None);
    }
    #[test]
    fn picks_smallest_new_enough_64bit() {
        let all = vec![j(25, true), j(17, true), j(21, false), j(8, true)];
        assert_eq!(pick(&all, 17).unwrap().major, 17);
        assert_eq!(pick(&all, 21).unwrap().major, 25);
        assert!(pick(&all, 26).is_none());
        assert!(pick(&[], 8).is_none());
    }
    #[test]
    fn messages_tell_the_truth() {
        assert!(missing_message(21, &[]).starts_with("No Java was found on this PC. Minecraft can't run without Java."));
        assert!(missing_message(21, &[j(17, true)]).contains("only Java 17"));
    }
    #[test]
    fn scan_never_panics() { let _ = scan(); }
}
