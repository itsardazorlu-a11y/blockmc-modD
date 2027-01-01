use blockmc_core::{
    launcher::{account::{self, Account, AccountList}, settings::{self, InstanceSettings}, install::{self, InstallProgress, InstallStatus, Launcher, ProgressFn}, java::{self, JavaInstall}, launch, logging},
    Category, InstalledMod, InstanceConfig, InstanceStore, Loader, Modrinth, ProjectDetails, ProjectKind, ScanReport, SearchPage, UpdateInfo, VersionInfo,
};
use serde::Serialize;
use std::{collections::{HashMap, HashSet, VecDeque}, path::{Path, PathBuf}, process::Command, sync::{Arc, Mutex}};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::oneshot;

const LOG_BUFFER_LINES: usize = 3000;

/// What the launcher is doing right now.
#[derive(Default)]
struct Runtime {
    installing: Mutex<HashSet<String>>,
    running: Mutex<HashMap<String, RunHandle>>,
}
struct RunHandle { kill: Option<oneshot::Sender<()>>, logs: Arc<Mutex<VecDeque<String>>> }

#[derive(Clone, Serialize)]
struct InstallDone { instance_id: String, ok: bool, error: Option<String> }
#[derive(Clone, Serialize)]
struct GameLine { instance_id: String, line: String }
#[derive(Clone, Serialize)]
struct GameExit { instance_id: String, code: Option<i32> }
#[derive(Serialize)]
struct JavaReport { installs: Vec<JavaInstall>, message: Option<String>, manual: Vec<String>, default: Option<String> }

fn data_root() -> Result<PathBuf, String> {
    dirs::data_dir().map(|d| d.join("BlockMC")).ok_or_else(|| "Could not find your user data folder.".to_string())
}
fn store() -> Result<InstanceStore, String> { Ok(InstanceStore::new(data_root()?)) }
fn load(id: &str) -> Result<(InstanceStore, InstanceConfig), String> {
    let s = store()?;
    let inst = s.get(id).map_err(|e| e.to_string())?;
    Ok((s, inst))
}

#[tauri::command]
fn set_language(lang: String) -> Result<(), String> {
    let lang = if lang == "tr" { "tr" } else { "en" };
    let root = data_root()?;
    std::fs::create_dir_all(&root).and_then(|_| std::fs::write(root.join("language"), lang)).map_err(|e| e.to_string())
}

#[tauri::command]
fn list_instances() -> Result<Vec<InstanceConfig>, String> { store()?.list().map_err(|e| e.to_string()) }

#[tauri::command]
fn create_instance(app: AppHandle, name: String, mc_version: String, loader: Loader) -> Result<InstanceConfig, String> {
    let cfg = store()?.create(&name, &mc_version, loader).map_err(|e| e.to_string())?;
    log("INFO", &format!("created instance '{}' ({} {:?})", cfg.name, cfg.mc_version, cfg.loader));
    start_install(app, cfg.id.clone());
    Ok(cfg)
}

/// Starts (or restarts) downloading the game for an instance. Progress arrives as events.
#[tauri::command]
fn install_instance(app: AppHandle, id: String) -> Result<(), String> {
    store()?.get(&id).map_err(|e| e.to_string())?;
    start_install(app, id);
    Ok(())
}

#[tauri::command]
fn install_states() -> Result<HashMap<String, InstallStatus>, String> {
    let s = store()?;
    let mut out = HashMap::new();
    for i in s.list().map_err(|e| e.to_string())? {
        let dir = s.instance_dir(&i.id).map_err(|e| e.to_string())?;
        out.insert(i.id, install::status(&dir));
    }
    Ok(out)
}

#[tauri::command]
fn rename_instance(id: String, name: String) -> Result<InstanceConfig, String> {
    store()?.rename(&id, &name).map_err(|e| e.to_string())
}

#[tauri::command]
fn duplicate_instance(id: String) -> Result<InstanceConfig, String> {
    store()?.duplicate(&id).map_err(|e| e.to_string())
}

#[tauri::command]
fn delete_instance(id: String) -> Result<(), String> { store()?.delete(&id).map_err(|e| e.to_string()) }

#[tauri::command]
async fn search_mods(mr: State<'_, Modrinth>, instance_id: String, kind: ProjectKind, query: String, sort: String, offset: u32, limit: u32) -> Result<SearchPage, String> {
    let (_, inst) = load(&instance_id)?;
    mr.search(&inst, kind, &query, &sort, offset, limit).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn search_modpacks(mr: State<'_, Modrinth>, query: String, sort: String, offset: u32, limit: u32, mc_version: Option<String>, loader: Option<String>, categories: Option<Vec<String>>, environments: Option<Vec<String>>) -> Result<SearchPage, String> {
    mr.search_modpacks(&query, &sort, offset, limit, mc_version.as_deref(), loader.as_deref(), categories.as_deref(), environments.as_deref()).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn game_versions(mr: State<'_, Modrinth>) -> Result<Vec<String>, String> {
    mr.game_versions().await.map_err(|e| e.to_string())
}

/// All Modrinth tag categories (for filtering modpacks).
#[tauri::command]
async fn tag_categories(mr: State<'_, Modrinth>) -> Result<Vec<Category>, String> {
    mr.tag_categories().await.map_err(|e| e.to_string())
}

#[tauri::command]
fn data_folder() -> Result<String, String> { Ok(data_root()?.to_string_lossy().into_owned()) }

#[tauri::command]
fn open_data_folder() -> Result<(), String> {
    let dir = data_root()?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    open_path(&dir)
}

#[tauri::command]
async fn install_modpack(app: AppHandle, mr: State<'_, Modrinth>, project_id: String, version_id: Option<String>) -> Result<InstanceConfig, String> {
    let cfg = mr.install_modpack(&store()?, &project_id, version_id.as_deref()).await.map_err(|e| e.to_string())?;
    log("INFO", &format!("installed modpack '{}'", cfg.name));
    // List the pack's mods in the installed list right away.
    if let Ok(s) = store() { if let Err(e) = mr.scan_instance(&s, &cfg.id).await { log("WARN", &format!("scan after modpack install failed: {e}")); } }
    start_install(app, cfg.id.clone());
    Ok(cfg)
}

#[tauri::command]
async fn install_project(mr: State<'_, Modrinth>, instance_id: String, project_id: String, kind: ProjectKind, version_id: Option<String>) -> Result<Vec<InstalledMod>, String> {
    let (s, inst) = load(&instance_id)?;
    mr.install_version(&s, &inst, &project_id, kind, version_id.as_deref()).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn repair_dependencies(mr: State<'_, Modrinth>, instance_id: String) -> Result<Vec<InstalledMod>, String> {
    let (s, inst) = load(&instance_id)?;
    mr.repair_dependencies(&s, &inst).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn list_installed(instance_id: String) -> Result<Vec<InstalledMod>, String> {
    blockmc_core::mods::list_installed(&store()?, &instance_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn dependents(instance_id: String, project_id: String) -> Result<Vec<String>, String> {
    blockmc_core::mods::dependents(&store()?, &instance_id, &project_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn remove_installed(instance_id: String, project_id: String) -> Result<(), String> {
    blockmc_core::mods::remove_installed(&store()?, &instance_id, &project_id).map_err(|e| e.to_string())
}

#[tauri::command]
async fn check_updates(mr: State<'_, Modrinth>, instance_id: String) -> Result<Vec<UpdateInfo>, String> {
    let (s, inst) = load(&instance_id)?;
    mr.check_updates(&s, &inst).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn update_project(mr: State<'_, Modrinth>, instance_id: String, project_id: String) -> Result<(), String> {
    let (s, inst) = load(&instance_id)?;
    mr.update(&s, &inst, &project_id).await.map_err(|e| e.to_string())
}

/// Every version of a mod or modpack, including betas and alphas, for the version picker.
/// With an instance it only lists versions that fit that instance.
#[tauri::command]
async fn project_versions(mr: State<'_, Modrinth>, instance_id: Option<String>, project_id: String, kind: Option<ProjectKind>) -> Result<Vec<VersionInfo>, String> {
    match instance_id {
        Some(id) => { let (_, inst) = load(&id)?; mr.list_versions(&project_id, Some((&inst, kind.unwrap_or(ProjectKind::Mod)))).await.map_err(|e| e.to_string()) }
        None => mr.list_versions(&project_id, None).await.map_err(|e| e.to_string()),
    }
}

/// Switches an installed mod, resource pack or shader to the exact version the player picked.
#[tauri::command]
async fn set_project_version(mr: State<'_, Modrinth>, instance_id: String, project_id: String, version_id: String) -> Result<(), String> {
    let (s, inst) = load(&instance_id)?;
    mr.change_version(&s, &inst, &project_id, Some(&version_id)).await.map_err(|e| e.to_string())?;
    log("INFO", &format!("instance {instance_id}: {project_id} switched to version {version_id}"));
    Ok(())
}

/// Description, categories and totals for a project's page.
#[tauri::command]
async fn project_details(mr: State<'_, Modrinth>, project_id: String) -> Result<ProjectDetails, String> {
    mr.project_details(&project_id).await.map_err(|e| e.to_string())
}

/// Adds mods that are in the instance's folders but missing from the installed list.
#[tauri::command]
async fn scan_instance(mr: State<'_, Modrinth>, instance_id: String) -> Result<ScanReport, String> {
    let s = store()?;
    let r = mr.scan_instance(&s, &instance_id).await.map_err(|e| e.to_string())?;
    log("INFO", &format!("scanned instance {instance_id}: {} added ({} recognised, {} unknown)", r.added, r.recognized, r.unknown));
    Ok(r)
}

/// Opens a link from a project description in the normal web browser.
#[tauri::command]
fn open_link(url: String) -> Result<(), String> {
    if !url.starts_with("https://") || url.len() > 2048 || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Only https links can be opened.".into());
    }
    open_path(Path::new(&url))
}

#[tauri::command]
fn open_instance_folder(id: String) -> Result<(), String> {
    let dir = store()?.instance_dir(&id).map_err(|e| e.to_string())?.join("minecraft");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    open_path(&dir)
}

fn log(level: &str, msg: &str) { if let Ok(r) = data_root() { logging::log(&r, level, msg); } }

fn start_install(app: AppHandle, id: String) {
    {
        let rt = app.state::<Runtime>();
        if !rt.installing.lock().unwrap().insert(id.clone()) { return }
    }
    tauri::async_runtime::spawn(async move {
        let result = async {
            let store = store()?;
            let a2 = app.clone();
            let cb: ProgressFn = Arc::new(move |p: InstallProgress| { let _ = a2.emit("install-progress", p); });
            app.state::<Launcher>().install_game(&store, &id, cb).await.map_err(|e| e.to_string())
        }.await;
        app.state::<Runtime>().installing.lock().unwrap().remove(&id);
        let _ = app.emit("install-done", InstallDone { instance_id: id, ok: result.is_ok(), error: result.err() });
    });
}

// ----- Java -----

/// Looks for Java on this PC. Tells the player plainly when there is none.
#[tauri::command]
async fn scan_java() -> Result<JavaReport, String> {
    let root = data_root()?;
    let manual = java::load_extra(&root);
    let m2 = manual.clone();
    let installs = tauri::async_runtime::spawn_blocking(move || java::scan_with(&m2)).await.map_err(|e| e.to_string())?;
    log("INFO", &format!("java scan: {} found ({})", installs.len(), installs.iter().map(|j| format!("{} at {}", j.version, j.path)).collect::<Vec<_>>().join("; ")));
    let message = installs.is_empty().then(|| "No Java was found on this PC. Minecraft can't run without Java. Install Java 21 or newer (for example from adoptium.net), then press Rescan. If Java is installed in an unusual place, use Add Java to point to it.".to_string());
    Ok(JavaReport { installs, message, manual, default: java::load_default(&root) })
}

/// Adds a Java the scan missed. `path` is the java file or the Java folder.
#[tauri::command]
async fn add_java(path: String) -> Result<JavaInstall, String> {
    let root = data_root()?;
    let j = tauri::async_runtime::spawn_blocking(move || java::add_extra(&root, &path)).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
    log("INFO", &format!("added Java {} by hand: {}", j.version, j.path));
    Ok(j)
}

/// Picks the Java all instances use unless they have their own choice. `None` goes back to automatic.
#[tauri::command]
async fn set_default_java(path: Option<String>) -> Result<(), String> {
    let root = data_root()?;
    let chosen = match path {
        Some(p) => Some(tauri::async_runtime::spawn_blocking(move || java::probe_path(&p)).await.map_err(|e| e.to_string())?
            .ok_or("That Java could not be started.")?.path),
        None => None,
    };
    log("INFO", &format!("default Java set to {}", chosen.as_deref().unwrap_or("automatic")));
    java::set_default(&root, chosen.as_deref()).map_err(|e| e.to_string())
}

/// The Java version the installed game needs, if it has been installed.
#[tauri::command]
fn required_java(id: String) -> Result<Option<u32>, String> {
    let dir = store()?.instance_dir(&id).map_err(|e| e.to_string())?;
    Ok(install::read_profile(&dir).ok().map(|p| p.java_major))
}

#[tauri::command]
fn remove_java(path: String) -> Result<(), String> {
    log("INFO", &format!("removed manual Java {path}"));
    java::remove_extra(&data_root()?, &path).map_err(|e| e.to_string())
}

// ----- offline account -----

#[tauri::command]
fn get_account() -> Result<Option<Account>, String> { Ok(account::load(&data_root()?)) }

#[tauri::command]
fn login_offline(name: String) -> Result<Account, String> {
    let a = account::login(&data_root()?, &name).map_err(|e| e.to_string())?;
    log("INFO", &format!("logged in offline as {}", a.username));
    Ok(a)
}

/// Authenticates with ely.by and saves the account with its access token.
#[tauri::command]
async fn ely_login(username: String, password: String) -> Result<Account, String> {
    let a = account::ely_login(&data_root()?, &username, &password).await.map_err(|e| e.to_string())?;
    log("INFO", &format!("logged in with ely.by as {}", a.username));
    Ok(a)
}

#[tauri::command]
fn list_accounts() -> Result<AccountList, String> { Ok(account::list(&data_root()?)) }

#[tauri::command]
fn switch_account(name: String) -> Result<Account, String> {
    let a = account::switch(&data_root()?, &name).map_err(|e| e.to_string())?;
    log("INFO", &format!("switched to account {}", a.username));
    Ok(a)
}

#[tauri::command]
fn remove_account(name: String) -> Result<(), String> {
    log("INFO", &format!("removed account {name}"));
    account::remove(&data_root()?, &name).map_err(|e| e.to_string())
}

// ----- per-instance settings -----

#[tauri::command]
fn get_settings(id: String) -> Result<InstanceSettings, String> {
    Ok(settings::load(&store()?.instance_dir(&id).map_err(|e| e.to_string())?))
}

#[tauri::command]
fn save_settings(id: String, settings: InstanceSettings) -> Result<InstanceSettings, String> {
    let dir = store()?.instance_dir(&id).map_err(|e| e.to_string())?;
    let saved = settings::save(&dir, &settings).map_err(|e| e.to_string())?;
    log("INFO", &format!("saved settings for instance {id}"));
    Ok(saved)
}

#[tauri::command]
fn logout() -> Result<(), String> { account::logout(&data_root()?).map_err(|e| e.to_string()) }

// ----- play -----

fn push_log(logs: &Mutex<VecDeque<String>>, line: String) {
    let mut l = logs.lock().unwrap();
    if l.len() >= LOG_BUFFER_LINES { l.pop_front(); }
    l.push_back(line);
}

#[tauri::command]
async fn play(app: AppHandle, id: String) -> Result<(), String> {
    let root = data_root()?;
    let s = store()?;
    let cfg = s.get(&id).map_err(|e| e.to_string())?;
    let dir = s.instance_dir(&id).map_err(|e| e.to_string())?;
    if app.state::<Runtime>().running.lock().unwrap().contains_key(&id) { return Err("This instance is already running.".into()) }
    match install::status(&dir) {
        InstallStatus::Ready => {}
        InstallStatus::Installing => return Err("The game is still downloading. Wait for it to finish.".into()),
        InstallStatus::Failed { error } => return Err(format!("The game download failed: {error}. Press Retry download.")),
        InstallStatus::Missing => return Err("The game has not been downloaded yet. Press Install game.".into()),
    }
    let acc = account::load(&root).ok_or("Log in first: type your player name.")?;
    let profile = install::read_profile(&dir).map_err(|e| e.to_string())?;
    let opts = settings::load(&dir);
    let extra = java::load_extra(&root);
    let installs = tauri::async_runtime::spawn_blocking(move || java::scan_with(&extra)).await.map_err(|e| e.to_string())?;
    let chosen = match opts.java_path.clone() {
        Some(path) => {
            // The player picked a specific Java for this instance: check it really works and is new enough.
            let j = tauri::async_runtime::spawn_blocking(move || java::probe_path(&path)).await.map_err(|e| e.to_string())?
                .ok_or("The Java you chose for this instance could not be started. Pick another one in the instance's Settings tab.")?;
            if j.major < profile.java_major {
                return Err(format!("This version of Minecraft needs Java {} or newer, but the Java chosen for this instance is Java {}. Change it in the instance's Settings tab.", profile.java_major, j.major));
            }
            Some(j)
        }
        None => {
            // Not chosen for this instance: use the default Java if it fits, otherwise pick automatically.
            let default = java::load_default(&root).and_then(|p| java::probe_path(&p)).filter(|j| j.is_64bit && j.major >= profile.java_major);
            default.or_else(|| java::pick(&installs, profile.java_major).cloned())
        }
    };
    let jv = match chosen {
        Some(j) => j,
        None => {
            let msg = java::missing_message(profile.java_major, &installs);
            log("ERROR", &format!("cannot launch '{}': {msg}", cfg.name));
            return Err(msg);
        }
    };
    // New instances start the game in Turkish if the launcher is in Turkish. An existing options.txt is left alone.
    let options = dir.join("minecraft").join("options.txt");
    if !options.exists() && std::fs::read_to_string(root.join("language")).is_ok_and(|l| l == "tr") {
        std::fs::create_dir_all(dir.join("minecraft")).and_then(|_| std::fs::write(&options, "lang:tr_tr\n")).map_err(|e| e.to_string())?;
    }
    let spec = launch::build(&root, &dir, &profile, &acc, &jv, &opts);
    log("INFO", &format!("launching '{}' as {} with Java {} ({})", cfg.name, acc.username, jv.version, jv.path));

    let logs = Arc::new(Mutex::new(VecDeque::new()));
    let (tx, rx) = oneshot::channel();
    app.state::<Runtime>().running.lock().unwrap().insert(id.clone(), RunHandle { kill: Some(tx), logs: logs.clone() });
    let _ = app.emit("game-started", id.clone());

    let log_file = dir.join("game.log");
    tauri::async_runtime::spawn(async move {
        let (a2, id2, logs2) = (app.clone(), id.clone(), logs.clone());
        let on_line: Arc<dyn Fn(String) + Send + Sync> = Arc::new(move |line| {
            push_log(&logs2, line.clone());
            let _ = a2.emit("game-line", GameLine { instance_id: id2.clone(), line });
        });
        let res = launch::run_game(spec, &log_file, on_line, rx).await;
        let code = match res {
            Ok(c) => { log("INFO", &format!("game '{}' exited with code {:?}", cfg.name, c)); c }
            Err(e) => { log("ERROR", &format!("game '{}' failed to start: {e}", cfg.name)); push_log(&logs, format!("[BlockMC] {e}")); Some(-1) }
        };
        // Keep the log buffer so it can still be read after the game closes.
        app.state::<Runtime>().running.lock().unwrap().remove(&id);
        app.state::<LastLogs>().0.lock().unwrap().insert(id.clone(), logs);
        let _ = app.emit("game-exit", GameExit { instance_id: id, code });
    });
    Ok(())
}

#[derive(Default)]
struct LastLogs(Mutex<HashMap<String, Arc<Mutex<VecDeque<String>>>>>);

#[tauri::command]
fn stop_game(rt: State<'_, Runtime>, id: String) -> Result<(), String> {
    if let Some(h) = rt.running.lock().unwrap().get_mut(&id) {
        if let Some(tx) = h.kill.take() { let _ = tx.send(()); }
    }
    Ok(())
}

#[tauri::command]
fn running_games(rt: State<'_, Runtime>) -> Vec<String> { rt.running.lock().unwrap().keys().cloned().collect() }

/// Console output of the current (or last) run of an instance.
#[tauri::command]
fn game_logs(rt: State<'_, Runtime>, last: State<'_, LastLogs>, id: String) -> Result<Vec<String>, String> {
    let live = rt.running.lock().unwrap().get(&id).map(|h| h.logs.clone());
    let buf = live.or_else(|| last.0.lock().unwrap().get(&id).cloned());
    if let Some(b) = buf { return Ok(b.lock().unwrap().iter().cloned().collect()) }
    // After a restart of BlockMC: fall back to the file from the last run.
    let path = store()?.instance_dir(&id).map_err(|e| e.to_string())?.join("game.log");
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<String> = text.lines().map(str::to_string).collect();
    Ok(lines[lines.len().saturating_sub(LOG_BUFFER_LINES)..].to_vec())
}

#[tauri::command]
fn open_logs_folder() -> Result<(), String> {
    let dir = data_root()?.join("logs");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    open_path(&dir)
}

fn open_path(p: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")] let prog = "explorer";
    #[cfg(target_os = "macos")] let prog = "open";
    #[cfg(all(unix, not(target_os = "macos")))] let prog = "xdg-open";
    Command::new(prog).arg(p).spawn().map(|_| ()).map_err(|e| format!("Could not open the folder: {e}"))
}



#[tauri::command]
async fn check_for_update() -> Result<String, String> {
    let current_version = env!("CARGO_PKG_VERSION");
    let client = reqwest::Client::new();
    let resp = client
        .get("https://api.github.com/repos/itsardazorlu-a11y/blockmc-modD/releases/latest")
        .header("User-Agent", "BlockMC")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let body: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    let latest_version = body["tag_name"]
        .as_str()
        .and_then(|v| v.strip_prefix("v"))
        .unwrap_or("0.0.0");
    if latest_version > current_version {
        Ok(format!("Update available: {} (current: {})", latest_version, current_version))
    } else {
        Ok("You are on the latest version.".to_string())
    }
}


/// Downloads an update installer from the given URL and saves it to a temp location.
/// Returns the local path of the downloaded file.
#[tauri::command]
async fn download_update(url: String) -> Result<String, String> {
    use std::env::temp_dir;
    use std::path::PathBuf;

    let client = reqwest::Client::new();
    let bytes = client
        .get(&url)
        .header("User-Agent", "BlockMC")
        .send()
        .await
        .map_err(|e| e.to_string())?
        .bytes()
        .await
        .map_err(|e| e.to_string())?;

    let file_name = url
        .split('/')
        .last()
        .unwrap_or("blockmc-update")
        .to_string();

    let mut path: PathBuf = temp_dir();
    path.push(format!("blockmc-update-{}", file_name));

    std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;

    log("INFO", &format!("download_update: saved {} bytes to {}", bytes.len(), path.display()));
    Ok(path.to_string_lossy().into_owned())
}

/// Launches the downloaded installer using the system default handler.
#[tauri::command]
fn launch_installer(path: String) -> Result<(), String> {
    use std::process::Command;
    use std::env::consts::OS;

    log("INFO", &format!("launch_installer: {} on {}", path, OS));

    match OS {
        "windows" => {
            Command::new("cmd")
                .args(["/C", "start", "", &path])
                .spawn()
                .map_err(|e| format!("Failed to launch installer: {e}"))?;
        }
        _ => {
            // Linux/macOS: try xdg-open or open
            let opener = if OS == "macos" { "open" } else { "xdg-open" };
            Command::new(opener)
                .arg(&path)
                .spawn()
                .map_err(|e| format!("Failed to launch installer: {e}"))?;
        }
    }

    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .manage(Modrinth::new())
        .manage(Launcher::new())
        .manage(Runtime::default())
        .manage(LastLogs::default())
        .setup(|app| {
            log("INFO", &format!("BlockMC {} started", env!("CARGO_PKG_VERSION")));
            // Downloads that were interrupted by closing the app pick up where they stopped.
            if let Ok(s) = store() {
                for i in s.list().unwrap_or_default() {
                    if let Ok(dir) = s.instance_dir(&i.id) {
                        if install::status(&dir) == InstallStatus::Installing { start_install(app.handle().clone(), i.id); }
                    }
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            set_language, install_instance, install_states, scan_java, add_java, remove_java, set_default_java, required_java, get_account, login_offline, ely_login, logout, list_accounts, switch_account, remove_account, get_settings, save_settings, play, stop_game, running_games, game_logs, open_logs_folder,
            check_for_update, download_update, launch_installer, list_instances, create_instance, rename_instance, duplicate_instance, delete_instance, search_mods, install_project,
            search_modpacks, game_versions, tag_categories, data_folder, open_data_folder, install_modpack, repair_dependencies, list_installed, remove_installed, dependents, check_updates, update_project, project_versions, set_project_version, project_details, scan_instance, open_link, open_instance_folder
        ])
        .run(tauri::generate_context!())
        .expect("error while running BlockMC");
}
