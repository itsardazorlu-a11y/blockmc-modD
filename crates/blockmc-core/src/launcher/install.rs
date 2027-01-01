//! Downloads Minecraft (vanilla, Fabric or Quilt) into a shared, hash-verified
//! cache at `<root>/shared` and prepares one instance to launch.
use crate::{error::CoreError, instance::{InstanceConfig, InstanceStore, Loader}, launcher::logging};
use futures_util::StreamExt;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;
use sha1::{Digest, Sha1};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed}, Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::io::AsyncWriteExt;

const UA: &str = concat!("blockmc/", env!("CARGO_PKG_VERSION"), " (github.com/itsardazorlu-a11y/BlockMc)");
const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const ASSET_BASE: &str = "https://resources.download.minecraft.net";
const DEFAULT_LIB_BASE: &str = "https://libraries.minecraft.net/";
const PARALLEL: usize = 16;

/// Live numbers shown in the Downloads screen.
#[derive(Debug, Clone, Serialize)]
pub struct InstallProgress {
    pub instance_id: String,
    pub stage: String,
    pub file: String,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub files_done: u32,
    pub files_total: u32,
    pub speed_bps: u64,
    pub eta_secs: Option<u64>,
}
pub type ProgressFn = Arc<dyn Fn(InstallProgress) + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum InstallStatus { Missing, Installing, Ready, Failed { error: String } }

/// Everything needed to start the game, already resolved for this OS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchProfile {
    pub version_id: String,
    pub main_class: String,
    pub java_major: u32,
    pub asset_index: String,
    /// Paths relative to `<root>/shared/libraries`.
    pub classpath: Vec<String>,
    /// Path relative to `<root>/shared`.
    pub client_jar: String,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,
}

// ---------- Mojang / loader JSON ----------

#[derive(Deserialize)] struct Manifest { versions: Vec<ManifestEntry> }
#[derive(Deserialize)] struct ManifestEntry { id: String, url: String }

#[derive(Deserialize, Clone, Default)]
struct VersionJson {
    #[serde(default)] id: String,
    #[serde(rename = "mainClass", default)] main_class: String,
    #[serde(default)] libraries: Vec<Library>,
    #[serde(default)] arguments: Option<Arguments>,
    #[serde(rename = "minecraftArguments", default)] minecraft_arguments: Option<String>,
    #[serde(rename = "assetIndex", default)] asset_index: Option<AssetIndexRef>,
    #[serde(default)] downloads: Option<VDownloads>,
    #[serde(rename = "javaVersion", default)] java_version: Option<JavaVer>,
}
#[derive(Deserialize, Clone, Default)] struct Arguments { #[serde(default)] game: Vec<Value>, #[serde(default)] jvm: Vec<Value> }
#[derive(Deserialize, Clone)] struct AssetIndexRef { id: String, url: String, #[serde(default)] sha1: Option<String>, #[serde(default)] size: u64 }
#[derive(Deserialize, Clone)] struct VDownloads { client: Option<Artifact> }
#[derive(Deserialize, Clone)] struct JavaVer { #[serde(rename = "majorVersion")] major: u32 }
#[derive(Deserialize, Clone)]
struct Library {
    name: String,
    #[serde(default)] url: Option<String>,
    #[serde(default)] sha1: Option<String>,
    #[serde(default)] size: Option<u64>,
    #[serde(default)] downloads: Option<LibDownloads>,
    #[serde(default)] rules: Vec<Rule>,
    #[serde(default)] natives: Option<HashMap<String, String>>,
}
#[derive(Deserialize, Clone, Default)]
struct LibDownloads { #[serde(default)] artifact: Option<Artifact>, #[serde(default)] classifiers: Option<HashMap<String, Artifact>> }
#[derive(Deserialize, Clone)]
struct Artifact { #[serde(default)] path: Option<String>, url: String, #[serde(default)] sha1: Option<String>, #[serde(default)] size: Option<u64> }
#[derive(Deserialize, Clone)] struct Rule { action: String, #[serde(default)] os: Option<RuleOs>, #[serde(default)] features: Option<Value> }
#[derive(Deserialize, Clone)] struct RuleOs { #[serde(default)] name: Option<String>, #[serde(default)] arch: Option<String> }
#[derive(Deserialize)] struct AssetIndex { objects: HashMap<String, AssetObj>, #[serde(default, rename = "virtual")] is_virtual: bool, #[serde(default)] map_to_resources: bool }
#[derive(Deserialize)] struct AssetObj { hash: String, #[serde(default)] size: u64 }
#[derive(Deserialize)] struct LoaderEntry { loader: LoaderVer }
#[derive(Deserialize)] struct LoaderVer { version: String, #[serde(default)] stable: Option<bool> }

// ---------- rules, arguments, paths ----------

fn os_name() -> &'static str { if cfg!(windows) { "windows" } else if cfg!(target_os = "macos") { "osx" } else { "linux" } }

fn arch_matches(a: &str) -> bool {
    match a {
        "x86" => cfg!(target_arch = "x86"),
        "x86_64" | "amd64" => cfg!(target_arch = "x86_64"),
        "arm64" | "aarch64" => cfg!(target_arch = "aarch64"),
        _ => false,
    }
}

fn rule_matches(r: &Rule) -> bool {
    // Feature rules (demo mode, custom resolution, quick play...) never apply to BlockMC.
    if r.features.is_some() { return false }
    if let Some(os) = &r.os {
        if os.name.as_deref().is_some_and(|n| n != os_name()) { return false }
        if os.arch.as_deref().is_some_and(|a| !arch_matches(a)) { return false }
    }
    true
}

fn rules_allow(rules: &[Rule]) -> bool {
    if rules.is_empty() { return true }
    let mut allow = false;
    for r in rules { if rule_matches(r) { allow = r.action == "allow"; } }
    allow
}

fn flatten_args(args: &[Value]) -> Vec<String> {
    let mut out = vec![];
    for a in args {
        match a {
            Value::String(s) => out.push(s.clone()),
            Value::Object(o) => {
                let rules: Vec<Rule> = o.get("rules").and_then(|r| serde_json::from_value(r.clone()).ok()).unwrap_or_default();
                if !rules_allow(&rules) { continue }
                match o.get("value") {
                    Some(Value::String(s)) => out.push(s.clone()),
                    Some(Value::Array(v)) => out.extend(v.iter().filter_map(|x| x.as_str().map(str::to_string))),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    out
}

/// "g:a:v[:classifier][@ext]" -> "g/a/v/a-v[-classifier].ext"
fn maven_path(name: &str) -> Option<String> {
    let (coords, ext) = name.split_once('@').unwrap_or((name, "jar"));
    let p: Vec<&str> = coords.split(':').collect();
    if p.len() < 3 { return None }
    let file = match p.get(3) { Some(c) => format!("{}-{}-{}.{}", p[1], p[2], c, ext), None => format!("{}-{}.{}", p[1], p[2], ext) };
    Some(format!("{}/{}/{}/{}", p[0].replace('.', "/"), p[1], p[2], file))
}

fn lib_key(name: &str) -> String {
    let p: Vec<&str> = name.split('@').next().unwrap_or(name).split(':').collect();
    format!("{}:{}:{}", p.first().unwrap_or(&""), p.get(1).unwrap_or(&""), p.get(3).unwrap_or(&""))
}

fn valid_mc(v: &str) -> bool { !v.is_empty() && v.len() <= 40 && v.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) }

pub fn is_trusted(url: &str) -> bool {
    const HOSTS: [&str; 10] = [
        "piston-meta.mojang.com", "piston-data.mojang.com", "launchermeta.mojang.com", "launcher.mojang.com",
        "libraries.minecraft.net", "resources.download.minecraft.net",
        "maven.fabricmc.net", "meta.fabricmc.net", "maven.quiltmc.org", "meta.quiltmc.org",
    ];
    let url = url.to_ascii_lowercase();
    match url.strip_prefix("https://") {
        Some(rest) => HOSTS.contains(&rest.split(['/', '?', '#']).next().unwrap_or("")),
        None => false,
    }
}

fn merge(mut base: VersionJson, over: VersionJson) -> VersionJson {
    if !over.main_class.is_empty() { base.main_class = over.main_class; }
    for l in over.libraries {
        let k = lib_key(&l.name);
        match base.libraries.iter().position(|x| lib_key(&x.name) == k) { Some(i) => base.libraries[i] = l, None => base.libraries.push(l) }
    }
    if let Some(oa) = over.arguments {
        let ba = base.arguments.get_or_insert_with(Arguments::default);
        ba.game.extend(oa.game);
        ba.jvm.extend(oa.jvm);
    }
    base
}

// ---------- download engine ----------

struct Job { url: String, dest: PathBuf, sha1: Option<String>, size: u64 }

#[derive(Default)]
struct Tracker {
    done: AtomicU64, total: AtomicU64, files_done: AtomicU32, files_total: AtomicU32,
    stage: Mutex<String>, file: Mutex<String>,
}
fn set_stage(t: &Tracker, s: &str) { *t.stage.lock().unwrap() = s.to_string(); }

fn hex(b: &[u8]) -> String { b.iter().map(|x| format!("{x:02x}")).collect() }

fn spawn_reporter(tr: Arc<Tracker>, id: String, cb: ProgressFn, stop: Arc<AtomicBool>) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let (mut last_done, mut last, mut speed) = (0u64, Instant::now(), 0f64);
        loop {
            tokio::time::sleep(Duration::from_millis(250)).await;
            let done = tr.done.load(Relaxed);
            let now = Instant::now();
            let dt = now.duration_since(last).as_secs_f64().max(0.001);
            let inst = done.saturating_sub(last_done) as f64 / dt;
            speed = if speed == 0.0 { inst } else { speed * 0.7 + inst * 0.3 };
            (last_done, last) = (done, now);
            let total = tr.total.load(Relaxed);
            cb(InstallProgress {
                instance_id: id.clone(),
                stage: tr.stage.lock().unwrap().clone(),
                file: tr.file.lock().unwrap().clone(),
                done_bytes: done, total_bytes: total,
                files_done: tr.files_done.load(Relaxed), files_total: tr.files_total.load(Relaxed),
                speed_bps: speed as u64,
                eta_secs: (speed > 1.0 && total > done).then(|| ((total - done) as f64 / speed) as u64),
            });
            if stop.load(Relaxed) { break }
        }
    })
}

async fn try_once(http: &reqwest::Client, job: &Job, part: &Path, tr: &Tracker, got: &mut u64) -> Result<(), CoreError> {
    let resp = http.get(&job.url).send().await?.error_for_status()?;
    let mut f = tokio::fs::File::create(part).await?;
    let mut h = Sha1::new();
    let mut s = resp.bytes_stream();
    while let Some(chunk) = s.next().await {
        let c = chunk?;
        h.update(&c);
        f.write_all(&c).await?;
        *got += c.len() as u64;
        tr.done.fetch_add(c.len() as u64, Relaxed);
    }
    f.flush().await?;
    drop(f);
    match &job.sha1 {
        Some(want) => { if !hex(&h.finalize()).eq_ignore_ascii_case(want) { return Err(CoreError::HashMismatch) } }
        None => { if job.size > 0 && *got != job.size { return Err(CoreError::HashMismatch) } }
    }
    Ok(())
}

async fn fetch(http: &reqwest::Client, job: &Job, tr: &Tracker) -> Result<(), CoreError> {
    if !is_trusted(&job.url) { return Err(CoreError::Launcher(format!("download blocked: {} is not a trusted Minecraft address", job.url))) }
    if let Some(parent) = job.dest.parent() { tokio::fs::create_dir_all(parent).await?; }
    *tr.file.lock().unwrap() = job.dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut part = job.dest.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let mut last = None;
    for attempt in 0..3u64 {
        let mut got = 0u64;
        match try_once(http, job, &part, tr, &mut got).await {
            Ok(()) => {
                tokio::fs::rename(&part, &job.dest).await?;
                tr.files_done.fetch_add(1, Relaxed);
                return Ok(());
            }
            Err(e) => {
                let cur = tr.done.load(Relaxed);
                tr.done.fetch_sub(got.min(cur), Relaxed);
                let _ = tokio::fs::remove_file(&part).await;
                last = Some(e);
                tokio::time::sleep(Duration::from_millis(400 * (attempt + 1))).await;
            }
        }
    }
    Err(last.unwrap_or(CoreError::NotFound))
}

fn already_ok(j: &Job) -> bool {
    match fs::metadata(&j.dest) { Ok(m) => m.is_file() && (j.size == 0 || m.len() == j.size), Err(_) => false }
}

async fn get_json<T: DeserializeOwned>(http: &reqwest::Client, url: &str) -> Result<T, CoreError> {
    if !is_trusted(url) { return Err(CoreError::Launcher(format!("download blocked: {url} is not a trusted Minecraft address"))) }
    Ok(http.get(url).send().await?.error_for_status()?.json().await?)
}

struct Resolved { classpath: Vec<String>, natives: Vec<PathBuf>, jobs: Vec<Job> }

fn resolve_libs(libs: &[Library], dir: &Path) -> Resolved {
    let mut r = Resolved { classpath: vec![], natives: vec![], jobs: vec![] };
    let mut seen = HashSet::new();
    for l in libs.iter().filter(|l| rules_allow(&l.rules)) {
        // Old-style natives: a classifier jar that must be unpacked.
        if let (Some(map), Some(dl)) = (&l.natives, l.downloads.as_ref().and_then(|d| d.classifiers.as_ref())) {
            if let Some(cls) = map.get(os_name()) {
                let cls = cls.replace("${arch}", if cfg!(target_pointer_width = "64") { "64" } else { "32" });
                if let Some(a) = dl.get(&cls) {
                    if let Some(p) = a.path.clone().or_else(|| maven_path(&format!("{}:{}", l.name, cls))) {
                        r.natives.push(dir.join(&p));
                        r.jobs.push(Job { url: a.url.clone(), dest: dir.join(&p), sha1: a.sha1.clone(), size: a.size.unwrap_or(0) });
                    }
                }
            }
        }
        let main = match l.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
            Some(a) if !a.url.is_empty() => a.path.clone().or_else(|| maven_path(&l.name)).map(|p| (p, a.url.clone(), a.sha1.clone(), a.size.unwrap_or(0))),
            Some(_) => None,
            None if l.natives.is_some() && l.url.is_none() && l.downloads.is_some() => None, // natives-only entry
            None => maven_path(&l.name).map(|p| {
                let base = l.url.clone().unwrap_or_else(|| DEFAULT_LIB_BASE.to_string());
                let base = if base.ends_with('/') { base } else { format!("{base}/") };
                (p.clone(), format!("{base}{p}"), l.sha1.clone(), l.size.unwrap_or(0))
            }),
        };
        if let Some((path, url, sha1, size)) = main {
            if seen.insert(path.clone()) {
                r.jobs.push(Job { url, dest: dir.join(&path), sha1, size });
                r.classpath.push(path);
            }
        }
    }
    r
}

fn extract_natives(jars: &[PathBuf], dest: &Path) -> Result<(), CoreError> {
    if dest.exists() { fs::remove_dir_all(dest)?; }
    if jars.is_empty() { return Ok(()) }
    fs::create_dir_all(dest)?;
    let bad = |e: zip::result::ZipError| CoreError::Launcher(format!("could not unpack a natives file: {e}"));
    for jar in jars {
        let mut z = zip::ZipArchive::new(fs::File::open(jar)?).map_err(bad)?;
        for i in 0..z.len() {
            let mut f = z.by_index(i).map_err(bad)?;
            if f.is_dir() { continue }
            let Some(name) = f.enclosed_name() else { continue };
            if name.starts_with("META-INF") { continue }
            let Some(fname) = name.file_name() else { continue };
            std::io::copy(&mut f, &mut fs::File::create(dest.join(fname))?)?;
        }
    }
    Ok(())
}

fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, data)?;
    fs::rename(tmp, path)
}

// ---------- public API ----------

pub fn status(inst_dir: &Path) -> InstallStatus {
    fs::read(inst_dir.join("install-state.json")).ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or(InstallStatus::Missing)
}
fn write_status(inst_dir: &Path, s: &InstallStatus) -> Result<(), CoreError> {
    write_atomic(&inst_dir.join("install-state.json"), &serde_json::to_vec_pretty(s)?)?;
    Ok(())
}
pub fn read_profile(inst_dir: &Path) -> Result<LaunchProfile, CoreError> {
    let b = fs::read(inst_dir.join("launch.json")).map_err(|_| CoreError::Launcher("This instance has not been installed yet.".into()))?;
    Ok(serde_json::from_slice(&b)?)
}

#[derive(Clone)]
pub struct Launcher { http: reqwest::Client }
impl Default for Launcher { fn default() -> Self { Self::new() } }

impl Launcher {
    pub fn new() -> Self {
        Self { http: reqwest::Client::builder().user_agent(UA).connect_timeout(Duration::from_secs(20)).build().expect("http client") }
    }

    /// Downloads the game for one instance and writes its launch profile.
    pub async fn install_game(&self, store: &InstanceStore, id: &str, cb: ProgressFn) -> Result<(), CoreError> {
        let root = store.root().to_path_buf();
        let inst_dir = store.instance_dir(id)?;
        let cfg = store.get(id)?;
        write_status(&inst_dir, &InstallStatus::Installing)?;
        logging::log(&root, "INFO", &format!("install start: '{}' Minecraft {} {:?}", cfg.name, cfg.mc_version, cfg.loader));
        let tr = Arc::new(Tracker::default());
        set_stage(&tr, "Preparing");
        let stop = Arc::new(AtomicBool::new(false));
        let reporter = spawn_reporter(tr.clone(), cfg.id.clone(), cb, stop.clone());
        let res = self.steps(store, &root, &inst_dir, &cfg, &tr).await;
        stop.store(true, Relaxed);
        let _ = reporter.await;
        match &res {
            Ok(()) => { write_status(&inst_dir, &InstallStatus::Ready)?; logging::log(&root, "INFO", &format!("install finished: '{}'", cfg.name)); }
            Err(e) => { let _ = write_status(&inst_dir, &InstallStatus::Failed { error: e.to_string() }); logging::log(&root, "ERROR", &format!("install failed: '{}': {e}", cfg.name)); }
        }
        res
    }

    async fn loader_profile(&self, loader: Loader, mc: &str) -> Result<Option<(VersionJson, String)>, CoreError> {
        let (name, base) = match loader {
            Loader::Vanilla => return Ok(None),
            Loader::Fabric => ("Fabric", "https://meta.fabricmc.net/v2/versions/loader"),
            Loader::Quilt => ("Quilt", "https://meta.quiltmc.org/v3/versions/loader"),
            Loader::Forge => ("Forge", "https://meta.fabricmc.net/v2/versions/forge"),
            Loader::Neoforge => ("NeoForge", "https://meta.neoforgemc.net/v1/versions/neoforge"),
        };
        let list: Vec<LoaderEntry> = get_json(&self.http, &format!("{base}/{mc}")).await?;
        let pick = list.iter().find(|l| l.loader.stable.unwrap_or(!l.loader.version.contains('-'))).or(list.first())
            .ok_or_else(|| CoreError::Launcher(format!("{name} doesn't support Minecraft {mc} (yet).")))?;
        let lv = pick.loader.version.clone();
        if !valid_mc(&lv) { return Err(CoreError::Launcher(format!("{name} returned an unexpected version name."))) }
        let profile: VersionJson = get_json(&self.http, &format!("{base}/{mc}/{lv}/profile/json")).await?;
        Ok(Some((profile, lv)))
    }

    async fn steps(&self, store: &InstanceStore, root: &Path, inst_dir: &Path, cfg: &InstanceConfig, tr: &Arc<Tracker>) -> Result<(), CoreError> {
        let mc = cfg.mc_version.trim();
        if !valid_mc(mc) { return Err(CoreError::Launcher(format!("\"{mc}\" is not a valid Minecraft version."))) }
        let shared = root.join("shared");
        let (libs_dir, assets_dir) = (shared.join("libraries"), shared.join("assets"));

        set_stage(tr, &format!("Looking up Minecraft {mc}"));
        let manifest: Manifest = get_json(&self.http, MANIFEST_URL).await?;
        let entry = manifest.versions.iter().find(|v| v.id == mc)
            .ok_or_else(|| CoreError::Launcher(format!("Minecraft {mc} was not found in Mojang's version list.")))?;
        let vanilla: VersionJson = get_json(&self.http, &entry.url).await?;
        let loader = self.loader_profile(cfg.loader, mc).await?;
        let merged = match &loader { Some((l, _)) => merge(vanilla.clone(), l.clone()), None => vanilla.clone() };

        let res = resolve_libs(&merged.libraries, &libs_dir);
        let client = vanilla.downloads.as_ref().and_then(|d| d.client.clone())
            .ok_or_else(|| CoreError::Launcher(format!("Mojang lists no client download for Minecraft {mc}.")))?;
        let client_rel = format!("versions/{mc}/{mc}.jar");
        let mut jobs = res.jobs;
        jobs.push(Job { url: client.url, dest: shared.join(&client_rel), sha1: client.sha1, size: client.size.unwrap_or(0) });

        // The asset index lists thousands of files, so fetch it first.
        let ai = vanilla.asset_index.clone().ok_or_else(|| CoreError::Launcher("Mojang lists no assets for this version.".into()))?;
        let index_path = assets_dir.join("indexes").join(format!("{}.json", ai.id));
        if !valid_mc(&ai.id) { return Err(CoreError::Launcher("Unexpected asset index name.".into())) }
        set_stage(tr, "Downloading asset list");
        let scratch = Tracker::default();
        fetch(&self.http, &Job { url: ai.url, dest: index_path.clone(), sha1: ai.sha1, size: ai.size }, &scratch).await?;
        let index: AssetIndex = serde_json::from_slice(&fs::read(&index_path)?)?;
        if index.is_virtual || index.map_to_resources { return Err(CoreError::Launcher(format!("Minecraft {mc} is too old for BlockMC."))) }
        let mut hashes = HashSet::new();
        for o in index.objects.values() {
            if o.hash.len() != 40 || !o.hash.chars().all(|c| c.is_ascii_hexdigit()) { continue }
            if hashes.insert(o.hash.clone()) {
                jobs.push(Job { url: format!("{ASSET_BASE}/{}/{}", &o.hash[..2], o.hash), dest: assets_dir.join("objects").join(&o.hash[..2]).join(&o.hash), sha1: Some(o.hash.clone()), size: o.size });
            }
        }

        // Skip what is already on disk, then download the rest in parallel.
        let mut dests = HashSet::new();
        jobs.retain(|j| dests.insert(j.dest.clone()) && !already_ok(j));
        tr.total.store(jobs.iter().map(|j| j.size).sum(), Relaxed);
        tr.files_total.store(jobs.len() as u32, Relaxed);
        set_stage(tr, "Downloading game files");
        logging::log(root, "INFO", &format!("downloading {} files for '{}'", jobs.len(), cfg.name));
        // Owned futures (not borrowed ones) keep this whole future `Send` for spawning.
        let mut stream = futures_util::stream::iter(jobs)
            .map(|j| { let (http, tr) = (self.http.clone(), tr.clone()); async move { fetch(&http, &j, &tr).await } })
            .buffer_unordered(PARALLEL);
        while let Some(r) = stream.next().await { r?; }
        drop(stream);

        set_stage(tr, "Finishing up");
        let natives = res.natives;
        let natives_dir = inst_dir.join("natives");
        tokio::task::spawn_blocking(move || extract_natives(&natives, &natives_dir)).await
            .map_err(|e| CoreError::Launcher(format!("internal error: {e}")))??;

        let (jvm, game) = match &merged.arguments {
            Some(a) => (flatten_args(&a.jvm), flatten_args(&a.game)),
            None => (vec![], merged.minecraft_arguments.as_deref().unwrap_or("").split_whitespace().map(str::to_string).collect()),
        };
        let mut jvm = jvm;
        if !jvm.iter().any(|a| a.contains("${natives_directory}")) { jvm.push("-Djava.library.path=${natives_directory}".into()); }
        if !jvm.iter().any(|a| a.contains("${classpath}")) { jvm.push("-cp".into()); jvm.push("${classpath}".into()); }
        let profile = LaunchProfile {
            version_id: mc.to_string(),
            main_class: merged.main_class.clone(),
            java_major: vanilla.java_version.as_ref().map(|j| j.major).unwrap_or(8),
            asset_index: ai.id,
            classpath: res.classpath,
            client_jar: client_rel,
            jvm_args: jvm,
            game_args: game,
        };
        fs::create_dir_all(inst_dir.join("minecraft"))?;
        write_atomic(&inst_dir.join("launch.json"), &serde_json::to_vec_pretty(&profile)?)?;
        store.set_loader_version(&cfg.id, loader.map(|(_, v)| v))?;
        let _ = merged.id;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rule(v: Value) -> Rule { serde_json::from_value(v).unwrap() }

    #[test]
    fn maven_paths() {
        assert_eq!(maven_path("net.fabricmc:fabric-loader:0.16.9").unwrap(), "net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar");
        assert_eq!(maven_path("org.lwjgl:lwjgl:3.3.3:natives-linux").unwrap(), "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar");
        assert!(maven_path("broken").is_none());
    }

    #[test]
    fn rules_follow_os_and_skip_features() {
        let me = os_name();
        let other = if me == "linux" { "windows" } else { "linux" };
        assert!(rules_allow(&[]));
        assert!(rules_allow(&[rule(json!({"action":"allow"})), rule(json!({"action":"disallow","os":{"name":other}}))]));
        assert!(!rules_allow(&[rule(json!({"action":"allow","os":{"name":other}}))]));
        assert!(!rules_allow(&[rule(json!({"action":"allow","features":{"is_demo_user":true}}))]));
        assert!(!rules_allow(&[rule(json!({"action":"allow"})), rule(json!({"action":"disallow","os":{"name":me}}))]));
    }

    #[test]
    fn flattens_arguments() {
        let me = os_name();
        let other = if me == "linux" { "windows" } else { "linux" };
        let a = vec![
            json!("--username"), json!("${auth_player_name}"),
            json!({"rules":[{"action":"allow","features":{"is_demo_user":true}}],"value":"--demo"}),
            json!({"rules":[{"action":"allow","os":{"name":me}}],"value":["-Xa","-Xb"]}),
            json!({"rules":[{"action":"allow","os":{"name":other}}],"value":"-Xnever"}),
        ];
        assert_eq!(flatten_args(&a), vec!["--username", "${auth_player_name}", "-Xa", "-Xb"]);
    }

    #[test]
    fn only_trusted_hosts() {
        assert!(is_trusted("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json"));
        assert!(is_trusted("https://maven.fabricmc.net/net/fabricmc/x.jar"));
        for bad in ["http://piston-meta.mojang.com/x", "https://evil.com/x", "https://piston-meta.mojang.com@evil.com/x", "https://piston-meta.mojang.com.evil.com/x", "ftp://libraries.minecraft.net/x"] {
            assert!(!is_trusted(bad), "{bad}");
        }
    }

    #[test]
    fn loader_libraries_replace_and_extend() {
        let v: VersionJson = serde_json::from_value(json!({"id":"1.21","mainClass":"net.minecraft.client.main.Main",
            "libraries":[{"name":"a:b:1"},{"name":"c:d:1"}],
            "arguments":{"game":["--x"],"jvm":["-Dv"]}})).unwrap();
        let f: VersionJson = serde_json::from_value(json!({"id":"fabric","mainClass":"net.fabricmc.loader.impl.launch.knot.KnotClient",
            "libraries":[{"name":"c:d:2","url":"https://maven.fabricmc.net/"},{"name":"e:f:1","url":"https://maven.fabricmc.net/"}],
            "arguments":{"game":[],"jvm":["-Df"]}})).unwrap();
        let m = merge(v, f);
        assert_eq!(m.main_class, "net.fabricmc.loader.impl.launch.knot.KnotClient");
        let names: Vec<_> = m.libraries.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, vec!["a:b:1", "c:d:2", "e:f:1"]);
        assert_eq!(flatten_args(&m.arguments.unwrap().jvm), vec!["-Dv", "-Df"]);
    }

    #[test]
    fn resolves_modern_and_maven_libraries() {
        let me = os_name();
        let libs: Vec<Library> = serde_json::from_value(json!([
            {"name":"com.mojang:logging:1.0","downloads":{"artifact":{"path":"com/mojang/logging/1.0/logging-1.0.jar","url":"https://libraries.minecraft.net/com/mojang/logging/1.0/logging-1.0.jar","sha1":"aa","size":5}}},
            {"name":"org.lwjgl:lwjgl:3.3.3:natives-x","rules":[{"action":"allow","os":{"name":"other-os"}}],"downloads":{"artifact":{"path":"x.jar","url":"https://libraries.minecraft.net/x.jar"}}},
            {"name":"net.fabricmc:intermediary:1.21","url":"https://maven.fabricmc.net/"},
            {"name":"org.old:native:1","natives":{me:"natives-${arch}"},"downloads":{"classifiers":{format!("natives-{}", if cfg!(target_pointer_width="64"){"64"}else{"32"}):{"path":"org/old/native/1/native-1-n.jar","url":"https://libraries.minecraft.net/n.jar"}}}}
        ])).unwrap();
        let r = resolve_libs(&libs, Path::new("/libs"));
        assert_eq!(r.classpath, vec!["com/mojang/logging/1.0/logging-1.0.jar", "net/fabricmc/intermediary/1.21/intermediary-1.21.jar"]);
        assert_eq!(r.natives.len(), 1);
        assert_eq!(r.jobs.len(), 3);
        assert!(r.jobs.iter().any(|j| j.url == "https://maven.fabricmc.net/net/fabricmc/intermediary/1.21/intermediary-1.21.jar"));
    }

    #[test]
    fn status_roundtrip_and_missing() {
        let t = tempfile::tempdir().unwrap();
        assert_eq!(status(t.path()), InstallStatus::Missing);
        write_status(t.path(), &InstallStatus::Failed { error: "boom".into() }).unwrap();
        assert_eq!(status(t.path()), InstallStatus::Failed { error: "boom".into() });
        write_status(t.path(), &InstallStatus::Ready).unwrap();
        assert_eq!(status(t.path()), InstallStatus::Ready);
    }
}
