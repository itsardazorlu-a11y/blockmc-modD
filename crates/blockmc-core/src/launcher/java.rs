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

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default()
}

/// Folders `depth` levels below `dir` (depth 0 is `dir` itself).
fn at_depth(dir: &Path, depth: u32) -> Vec<PathBuf> {
    if depth == 0 { return vec![dir.to_path_buf()] }
    subdirs(dir).iter().flat_map(|d| at_depth(d, depth - 1)).collect()
}

fn looks_like_jdk(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    ["jdk", "jre", "java", "openjdk", "temurin", "zulu", "corretto", "graalvm", "liberica", "semeru", "sapmachine", "dragonwell", "microsoft"].iter().any(|p| n.starts_with(p))
}

/// Every place a `java` executable can sit inside a Java home. Debian's JRE-only
/// packages (Java 8) keep it in `jre/bin`, macOS bundles in `Contents/Home/bin`.
fn executables_in(home: &Path) -> [PathBuf; 3] {
    [home.join("bin").join(exe()), home.join("jre/bin").join(exe()), home.join("Contents/Home/bin").join(exe())]
}

/// Turns what the player picked (the java file or a Java folder) into the java executable.
pub fn resolve_exe(p: &Path) -> Option<PathBuf> {
    if p.is_file() { return Some(p.to_path_buf()) }
    executables_in(p).into_iter().find(|c| c.is_file())
}

fn candidates() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = vec![];
    if let Some(h) = env::var_os("JAVA_HOME") { out.extend(executables_in(Path::new(&h))); }
    if let Some(p) = env::var_os("PATH") { for d in env::split_paths(&p) { out.push(d.join(exe())); } }

    // (folder, levels down) where Java homes are found.
    let mut roots: Vec<(PathBuf, u32)> = vec![];
    let mut homes_directly_in: Vec<PathBuf> = vec![]; // folders whose JDK-looking children are homes
    if cfg!(target_os = "linux") {
        for r in ["/usr/lib/jvm", "/usr/lib64/jvm", "/usr/lib32/jvm", "/usr/lib/java", "/usr/java", "/opt/java", "/opt/jdk", "/opt/jdks", "/opt/jvm", "/home/linuxbrew/.linuxbrew/opt"] { roots.push((r.into(), 1)); }
        homes_directly_in.push("/opt".into());
    }
    if cfg!(target_os = "macos") {
        for r in ["/Library/Java/JavaVirtualMachines", "/opt/homebrew/opt", "/usr/local/opt"] { roots.push((r.into(), 1)); }
    }
    if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "LOCALAPPDATA"] {
            if let Some(pf) = env::var_os(var) {
                let pf = PathBuf::from(pf);
                for v in ["Java", "Eclipse Adoptium", "Eclipse Foundation", "AdoptOpenJDK", "Microsoft", "Zulu", "BellSoft", "Amazon Corretto", "Semeru", "Programs/Eclipse Adoptium"] { roots.push((pf.join(v), 1)); }
            }
        }
        if let Some(a) = env::var_os("APPDATA") { roots.push((PathBuf::from(a).join(".minecraft/runtime"), 3)); }
    }
    if let Some(h) = home() {
        for r in [".jdks", ".sdkman/candidates/java", ".gradle/jdks", ".asdf/installs/java", ".jabba/jdk", "Library/Java/JavaVirtualMachines", ".local/share/mise/installs/java", ".local/share/jdks"] { roots.push((h.join(r), 1)); }
        // Mojang's own bundled runtimes: runtime/<component>/<os>/<component>
        roots.push((h.join(".minecraft/runtime"), 3));
        // A JDK unpacked straight into the home folder, like ~/jdk-25.
        homes_directly_in.push(h);
    }
    for (root, depth) in roots { for home in at_depth(&root, depth) { out.extend(executables_in(&home)); } }
    for dir in homes_directly_in {
        for child in subdirs(&dir) {
            if child.file_name().is_some_and(|n| looks_like_jdk(&n.to_string_lossy())) { out.extend(executables_in(&child)); }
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
    let out = match rx.recv_timeout(Duration::from_secs(10)) {
        Ok(s) => { let _ = child.wait(); s }
        Err(_) => { let _ = child.kill(); let _ = child.wait(); return None }
    };
    let (version, is_64bit) = parse_version_output(&out)?;
    Some(JavaInstall { path: path.to_string_lossy().into_owned(), major: parse_major(&version)?, version, is_64bit })
}

/// Checks one specific Java chosen by the player (the java file or a Java folder).
/// The returned path is the real location, so it matches what a scan reports.
pub fn probe_path(path: &str) -> Option<JavaInstall> {
    let exe = std::fs::canonicalize(resolve_exe(Path::new(path.trim()))?).ok()?;
    probe(&exe)
}

/// Looks in JAVA_HOME, PATH, the usual install folders and any Java the player added by hand.
/// Newest version first. Every Java found is listed; the scan never stops at the first one.
pub fn scan_with(extra: &[String]) -> Vec<JavaInstall> {
    let mut seen = HashSet::new();
    let mut unique: Vec<PathBuf> = vec![];
    let manual = extra.iter().filter_map(|e| resolve_exe(Path::new(e)));
    for c in candidates().into_iter().chain(manual) {
        let Ok(real) = std::fs::canonicalize(&c) else { continue };
        if real.is_file() && seen.insert(real.clone()) { unique.push(real); }
    }
    // Probe in parallel: each `java -version` can take a moment on a slow PC.
    let mut found: Vec<JavaInstall> = std::thread::scope(|sc| {
        let handles: Vec<_> = unique.iter().map(|p| sc.spawn(move || probe(p))).collect();
        handles.into_iter().filter_map(|h| h.join().ok().flatten()).collect()
    });
    found.sort_by(|a, b| b.major.cmp(&a.major).then(a.path.cmp(&b.path)));
    found
}

pub fn scan() -> Vec<JavaInstall> { scan_with(&[]) }

// ----- Javas the player added by hand, saved in `<root>/java-extra.json` -----

pub fn load_extra(root: &Path) -> Vec<String> {
    std::fs::read(root.join("java-extra.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save_extra(root: &Path, list: &[String]) -> Result<(), crate::error::CoreError> {
    std::fs::create_dir_all(root)?;
    std::fs::write(root.join("java-extra.json"), serde_json::to_vec_pretty(list)?)?;
    Ok(())
}

/// The Java every instance uses unless it has its own choice (`<root>/java-default.txt`).
pub fn load_default(root: &Path) -> Option<String> {
    std::fs::read_to_string(root.join("java-default.txt")).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn set_default(root: &Path, path: Option<&str>) -> Result<(), crate::error::CoreError> {
    let file = root.join("java-default.txt");
    match path {
        Some(p) => { std::fs::create_dir_all(root)?; std::fs::write(file, p)?; Ok(()) }
        None => match std::fs::remove_file(file) { Ok(()) => Ok(()), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()), Err(e) => Err(e.into()) },
    }
}

/// Remembers a Java the scan missed. Fails if the path is not a working Java.
pub fn add_extra(root: &Path, path: &str) -> Result<JavaInstall, crate::error::CoreError> {
    let j = probe_path(path).ok_or_else(|| crate::error::CoreError::Launcher("That does not look like a working Java. Pick the java file itself or the Java folder that contains bin/java.".into()))?;
    let mut list = load_extra(root);
    if !list.contains(&j.path) { list.push(j.path.clone()); save_extra(root, &list)?; }
    Ok(j)
}

pub fn remove_extra(root: &Path, path: &str) -> Result<(), crate::error::CoreError> {
    let list: Vec<String> = load_extra(root).into_iter().filter(|p| p != path).collect();
    save_extra(root, &list)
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
    fn finds_jre_only_and_loose_jdk_layouts() {
        let t = tempfile::tempdir().unwrap();
        let jre8 = t.path().join("java-8-openjdk-amd64");
        std::fs::create_dir_all(jre8.join("jre/bin")).unwrap();
        std::fs::write(jre8.join("jre/bin").join(exe()), "").unwrap();
        assert_eq!(resolve_exe(&jre8), Some(jre8.join("jre/bin").join(exe())));
        let jdk25 = t.path().join("jdk-25+36");
        std::fs::create_dir_all(jdk25.join("bin")).unwrap();
        std::fs::write(jdk25.join("bin").join(exe()), "").unwrap();
        assert_eq!(resolve_exe(&jdk25), Some(jdk25.join("bin").join(exe())));
        assert_eq!(resolve_exe(&jdk25.join("bin").join(exe())), Some(jdk25.join("bin").join(exe())));
        assert_eq!(resolve_exe(t.path()), None);
        assert!(at_depth(t.path(), 1).len() == 2 && at_depth(t.path(), 0) == vec![t.path().to_path_buf()]);
        for yes in ["jdk-25+36", "java-8-openjdk-amd64", "OpenJDK21", "temurin-21", "zulu21.30"] { assert!(looks_like_jdk(yes), "{yes}"); }
        for no in ["firefox", "google", "node"] { assert!(!looks_like_jdk(no), "{no}"); }
    }
    #[test]
    fn manual_javas_must_work_and_are_remembered() {
        let t = tempfile::tempdir().unwrap();
        assert!(add_extra(t.path(), "/definitely/not/java").is_err());
        assert!(load_extra(t.path()).is_empty());
        remove_extra(t.path(), "/nothing").unwrap();
    }
    #[test]
    fn default_java_roundtrip() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(load_default(t.path()), None);
        set_default(t.path(), Some("/x/java")).unwrap();
        assert_eq!(load_default(t.path()), Some("/x/java".into()));
        set_default(t.path(), None).unwrap();
        assert_eq!(load_default(t.path()), None);
        set_default(t.path(), None).unwrap();
    }
    #[test]
    fn scan_never_panics() { let _ = scan(); }
}
