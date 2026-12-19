//! Builds the Java command line for an instance and runs the game while
//! streaming everything it prints to the launcher and to `game.log`.
use crate::{error::CoreError, launcher::{account::Account, install::LaunchProfile, java::JavaInstall, settings::InstanceSettings}};
use std::{io::Write, path::{Path, PathBuf}, process::Stdio, sync::{Arc, Mutex}};
use tokio::{io::{AsyncBufReadExt, AsyncRead, BufReader}, sync::oneshot};

pub const DEFAULT_MEMORY_MB: u32 = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchSpec { pub java: PathBuf, pub args: Vec<String>, pub cwd: PathBuf }

fn subst(s: &str, vars: &[(&str, String)]) -> String {
    let mut out = s.to_string();
    for (k, v) in vars { out = out.replace(&format!("${{{k}}}"), v); }
    out
}

pub fn build(root: &Path, inst_dir: &Path, p: &LaunchProfile, acc: &Account, java: &JavaInstall, settings: &InstanceSettings) -> LaunchSpec {
    let memory_mb = settings.memory_mb.unwrap_or(DEFAULT_MEMORY_MB);
    let shared = root.join("shared");
    let libs = shared.join("libraries");
    let sep = if cfg!(windows) { ";" } else { ":" };
    let mut cp: Vec<String> = p.classpath.iter().map(|r| libs.join(r).to_string_lossy().into_owned()).collect();
    cp.push(shared.join(&p.client_jar).to_string_lossy().into_owned());
    let s = |p: PathBuf| p.to_string_lossy().into_owned();
    let vars: Vec<(&str, String)> = vec![
        ("auth_player_name", acc.username.clone()),
        ("auth_uuid", acc.uuid.clone()),
        ("auth_access_token", "0".into()),
        ("auth_session", "0".into()),
        ("auth_xuid", "0".into()),
        ("clientid", "0".into()),
        ("user_type", "legacy".into()),
        ("user_properties", "{}".into()),
        ("version_name", p.version_id.clone()),
        ("version_type", "release".into()),
        ("game_directory", s(inst_dir.join("minecraft"))),
        ("assets_root", s(shared.join("assets"))),
        ("game_assets", s(shared.join("assets"))),
        ("assets_index_name", p.asset_index.clone()),
        ("natives_directory", s(inst_dir.join("natives"))),
        ("library_directory", s(libs.clone())),
        ("classpath_separator", sep.into()),
        ("classpath", cp.join(sep)),
        ("launcher_name", "BlockMC".into()),
        ("launcher_version", env!("CARGO_PKG_VERSION").into()),
    ];
    let mut args = vec![format!("-Xmx{memory_mb}M"), format!("-Xms{}M", memory_mb.min(512))];
    args.extend(p.jvm_args.iter().map(|a| subst(a, &vars)));
    args.extend(settings.extra_jvm_args());
    args.push(p.main_class.clone());
    args.extend(p.game_args.iter().map(|a| subst(a, &vars)));
    if let (Some(w), Some(h)) = (settings.width, settings.height) {
        args.extend(["--width".to_string(), w.to_string(), "--height".to_string(), h.to_string()]);
    }
    if settings.fullscreen { args.push("--fullscreen".to_string()); }
    LaunchSpec { java: PathBuf::from(&java.path), args, cwd: inst_dir.join("minecraft") }
}

fn pump<R: AsyncRead + Unpin + Send + 'static>(r: R, file: Arc<Mutex<std::fs::File>>, cb: Arc<dyn Fn(String) + Send + Sync>) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut rd = BufReader::new(r);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match rd.read_until(b'\n', &mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let line = String::from_utf8_lossy(&buf).trim_end_matches(['\r', '\n']).to_string();
                    if let Ok(mut f) = file.lock() { let _ = writeln!(f, "{line}"); }
                    cb(line);
                }
            }
        }
    })
}

/// Runs the game until it exits or `kill` fires. Returns the exit code.
pub async fn run_game(spec: LaunchSpec, log_file: &Path, on_line: Arc<dyn Fn(String) + Send + Sync>, mut kill: oneshot::Receiver<()>) -> Result<Option<i32>, CoreError> {
    std::fs::create_dir_all(&spec.cwd)?;
    let mut cmd = tokio::process::Command::new(&spec.java);
    cmd.args(&spec.args).current_dir(&spec.cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let mut child = cmd.spawn().map_err(|e| CoreError::Launcher(format!("Could not start Java ({}): {e}", spec.java.display())))?;
    let file = Arc::new(Mutex::new(std::fs::File::create(log_file)?));
    let mut pumps = vec![];
    if let Some(o) = child.stdout.take() { pumps.push(pump(o, file.clone(), on_line.clone())); }
    if let Some(e) = child.stderr.take() { pumps.push(pump(e, file.clone(), on_line.clone())); }
    let status = tokio::select! {
        s = child.wait() => s?,
        r = &mut kill => {
            if r.is_ok() { let _ = child.kill().await; }
            child.wait().await?
        }
    };
    // A grandchild process could keep the pipes open; don't wait on them forever.
    for p in pumps { let _ = tokio::time::timeout(std::time::Duration::from_secs(2), p).await; }
    Ok(status.code())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> LaunchProfile {
        LaunchProfile {
            version_id: "1.21.1".into(), main_class: "net.fabricmc.loader.impl.launch.knot.KnotClient".into(), java_major: 21,
            asset_index: "17".into(), classpath: vec!["a/b.jar".into(), "c/d.jar".into()], client_jar: "versions/1.21.1/1.21.1.jar".into(),
            jvm_args: vec!["-Djava.library.path=${natives_directory}".into(), "-cp".into(), "${classpath}".into()],
            game_args: vec!["--username".into(), "${auth_player_name}".into(), "--uuid".into(), "${auth_uuid}".into(), "--assetIndex".into(), "${assets_index_name}".into(), "--gameDir".into(), "${game_directory}".into()],
        }
    }

    #[test]
    fn builds_a_complete_command() {
        let acc = Account { username: "Alex".into(), uuid: "u-u-i-d".into() };
        let java = JavaInstall { path: "/usr/bin/java".into(), version: "21".into(), major: 21, is_64bit: true };
        let spec = build(Path::new("/r"), Path::new("/r/instances/x"), &profile(), &acc, &java, &InstanceSettings { memory_mb: Some(2048), jvm_args: "-XX:+UseZGC".into(), width: Some(1280), height: Some(720), fullscreen: true, ..Default::default() });
        assert_eq!(spec.args[0], "-Xmx2048M");
        assert!(spec.args.contains(&"-XX:+UseZGC".to_string()));
        let tail = &spec.args[spec.args.len() - 5..];
        assert_eq!(tail, ["--width", "1280", "--height", "720", "--fullscreen"]);
        assert!(spec.args.iter().all(|a| !a.contains("${")), "{:?}", spec.args);
        let i = spec.args.iter().position(|a| a == "net.fabricmc.loader.impl.launch.knot.KnotClient").unwrap();
        assert_eq!(&spec.args[i + 1..i + 5], ["--username", "Alex", "--uuid", "u-u-i-d"]);
        let zgc = spec.args.iter().position(|a| a == "-XX:+UseZGC").unwrap();
        assert!(zgc < i, "extra JVM flags must come before the main class");
        let cp = spec.args.iter().position(|a| a == "-cp").unwrap() + 1;
        assert!(spec.args[cp].contains("b.jar") && spec.args[cp].ends_with("1.21.1.jar"));
        assert_eq!(spec.cwd, Path::new("/r/instances/x/minecraft"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn streams_output_and_exit_code() {
        let t = tempfile::tempdir().unwrap();
        let lines = Arc::new(Mutex::new(vec![]));
        let l2 = lines.clone();
        let (_tx, rx) = oneshot::channel();
        let spec = LaunchSpec { java: "/bin/sh".into(), args: vec!["-c".into(), "echo out; echo err 1>&2; exit 3".into()], cwd: t.path().join("mc") };
        let code = run_game(spec, &t.path().join("game.log"), Arc::new(move |l| l2.lock().unwrap().push(l)), rx).await.unwrap();
        assert_eq!(code, Some(3));
        let mut got = lines.lock().unwrap().clone();
        got.sort();
        assert_eq!(got, vec!["err", "out"]);
        assert!(std::fs::read_to_string(t.path().join("game.log")).unwrap().contains("out"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn can_be_stopped() {
        let t = tempfile::tempdir().unwrap();
        let (tx, rx) = oneshot::channel();
        let spec = LaunchSpec { java: "/bin/sh".into(), args: vec!["-c".into(), "sleep 30".into()], cwd: t.path().to_path_buf() };
        let h = tokio::spawn({ let p = t.path().join("g.log"); async move { run_game(spec, &p, Arc::new(|_| {}), rx).await } });
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        tx.send(()).unwrap();
        let code = tokio::time::timeout(std::time::Duration::from_secs(8), h).await.unwrap().unwrap().unwrap();
        assert_ne!(code, Some(0));
    }
}
