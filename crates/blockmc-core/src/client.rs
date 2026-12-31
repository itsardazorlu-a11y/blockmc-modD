//! Modrinth API client and the install / update workflows built on mods.rs.
use crate::{error::CoreError, instance::{InstanceConfig, InstanceStore}, modpack, mods::*};
use serde::{Deserialize, Serialize};
use sha1::Sha1;
use sha2::{Digest, Sha512};
use std::{collections::{HashMap, HashSet}, fs, io::{Read, Write}, path::{Path, PathBuf}};

const API: &str = "https://api.modrinth.com/v2";
const UA: &str = concat!("blockmc/", env!("CARGO_PKG_VERSION"), " (github.com/itsardazorlu-a11y/BlockMc)");
const SORTS: [&str; 5] = ["relevance", "downloads", "follows", "newest", "updated"];
const MAX_PROJECTS_PER_INSTALL: usize = 40;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hit {
    pub project_id: String,
    #[serde(default)] pub title: String,
    #[serde(default)] pub description: String,
    #[serde(default)] pub icon_url: Option<String>,
    #[serde(default)] pub downloads: u64,
    #[serde(default)] pub author: String,
    #[serde(default)] pub follows: u64,
    #[serde(default)] pub categories: Vec<String>,
    /// ISO-8601 timestamp of the last project update (for "4 days ago").
    #[serde(default)] pub date_modified: Option<String>,
    /// Modrinth's client side support: required / optional / unsupported.
    #[serde(default)] pub client_side: Option<String>,
    /// Modrinth's server side support: required / optional / unsupported.
    #[serde(default)] pub server_side: Option<String>,
}
/// Everything the project page shows besides the version list.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectDetails {
    pub id: String,
    #[serde(default)] pub slug: String,
    #[serde(default)] pub title: String,
    #[serde(default)] pub description: String,
    /// The long description, written in Markdown.
    #[serde(default)] pub body: String,
    #[serde(default)] pub icon_url: Option<String>,
    #[serde(default)] pub downloads: u64,
    #[serde(default)] pub followers: u64,
    #[serde(default)] pub categories: Vec<String>,
    #[serde(default)] pub game_versions: Vec<String>,
    #[serde(default)] pub loaders: Vec<String>,
    #[serde(default)] pub project_type: String,
}

/// A Modrinth tag category (e.g. adventure, optimization, fabric) as returned by /tag/category.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    #[serde(default)] pub icon: Option<String>,
    #[serde(default)] pub name: String,
    #[serde(default)] pub project_type: String,
    #[serde(default)] pub header: String,
}

/// What a scan of an instance's folders found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ScanReport {
    /// New entries added to the installed list.
    pub added: usize,
    /// Of those, files recognised on Modrinth (they get a real name, version and can be updated).
    pub recognized: usize,
    /// Of those, files Modrinth does not know (kept under their file name).
    pub unknown: usize,
}

#[derive(Deserialize)]
struct ProjectTitle { id: String, title: String }

struct Found { kind: ProjectKind, filename: String, sha1: String, sha512: String }

/// Mod, resource pack and shader files on disk that the installed list does not know yet.
fn untracked_files(idir: &Path, known: &HashSet<String>) -> Vec<(ProjectKind, String)> {
    let mut out = vec![];
    for kind in [ProjectKind::Mod, ProjectKind::Resourcepack, ProjectKind::Shader] {
        let Ok(rd) = fs::read_dir(content_dir(idir, kind)) else { continue };
        let mut names: Vec<String> = rd.flatten().filter(|e| e.path().is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        for name in names {
            if name.to_ascii_lowercase().ends_with(kind.ext()) && safe_filename(&name, kind).is_ok() && !known.contains(&format!("{}/{}", kind.folder(), name)) {
                out.push((kind, name));
            }
        }
    }
    out
}

fn hash_file(path: &Path) -> std::io::Result<(String, String)> {
    let mut f = fs::File::open(path)?;
    let (mut a, mut b) = (Sha1::new(), Sha512::new());
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 { break }
        a.update(&buf[..n]);
        b.update(&buf[..n]);
    }
    Ok((format!("{:x}", a.finalize()), format!("{:x}", b.finalize())))
}

#[derive(Deserialize)]
struct SearchResponse { hits: Vec<Hit>, #[serde(default)] total_hits: u64 }

#[derive(Debug, Clone, Serialize)]
pub struct SearchPage { pub hits: Vec<Hit>, pub total_hits: u64 }
#[derive(Deserialize)]
struct Project { title: String }

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo { pub project_id: String, pub title: String, pub current: String, pub latest: String }

pub struct Modrinth { http: reqwest::Client }

impl Default for Modrinth { fn default() -> Self { Self::new() } }

impl Modrinth {
    pub fn new() -> Self {
        Self { http: reqwest::Client::builder().user_agent(UA).build().expect("http client") }
    }

    async fn search_raw(&self, query: &str, facets: Vec<Vec<String>>, sort: &str, offset: u32, limit: u32) -> Result<SearchPage, CoreError> {
        let sort = if SORTS.contains(&sort) { sort } else { "relevance" };
        let limit = limit.clamp(1, 50).to_string();
        let offset = offset.to_string();
        let facets = serde_json::to_string(&facets)?;
        let resp: SearchResponse = self.http.get(format!("{API}/search"))
            .query(&[("query", query), ("facets", facets.as_str()), ("limit", limit.as_str()), ("index", sort), ("offset", offset.as_str())])
            .send().await?.error_for_status()?.json().await?;
        Ok(SearchPage { hits: resp.hits, total_hits: resp.total_hits })
    }

    pub async fn search(&self, inst: &InstanceConfig, kind: ProjectKind, query: &str, sort: &str, offset: u32, limit: u32) -> Result<SearchPage, CoreError> {
        let mut facets: Vec<Vec<String>> = vec![
            vec![format!("project_type:{}", kind.api_name())],
            vec![format!("versions:{}", inst.mc_version)],
        ];
        if kind == ProjectKind::Mod {
            facets.push(compatible_loaders(inst.loader)?.iter().map(|l| format!("categories:{l}")).collect());
        }
        self.search_raw(query, facets, sort, offset, limit).await
    }

    pub async fn search_modpacks(&self, query: &str, sort: &str, offset: u32, limit: u32, mc_version: Option<&str>, loader: Option<&str>, categories: Option<&[String]>, environments: Option<&[String]>) -> Result<SearchPage, CoreError> {
        let mut facets: Vec<Vec<String>> = vec![vec!["project_type:modpack".to_string()]];
        if let Some(v) = mc_version.filter(|v| !v.is_empty()) {
            if !valid_mc_version(v) { return Err(CoreError::Unsupported("Invalid Minecraft version.".into())) }
            facets.push(vec![format!("versions:{v}")]);
        }
        if let Some(l) = loader.filter(|l| !l.is_empty()) {
            if !["fabric", "forge", "neoforge", "quilt"].contains(&l) { return Err(CoreError::Unsupported("Unknown mod loader.".into())) }
            facets.push(vec![format!("categories:{l}")]);
        }
        if let Some(cats) = categories.filter(|c| !c.is_empty()) {
            facets.push(cats.iter().map(|c| format!("categories:{c}")).collect());
        }
        if let Some(envs) = environments.filter(|e| !e.is_empty()) {
            for env in envs {
                match env.as_str() {
                    "client" => facets.push(vec!["client_side:required".into(), "client_side:optional".into()]),
                    "server" => facets.push(vec!["server_side:required".into(), "server_side:optional".into()]),
                    _ => return Err(CoreError::Unsupported("Unknown environment.".into())),
                }
            }
        }
        self.search_raw(query, facets, sort, offset, limit).await
    }

    /// All tag categories Modrinth knows about (e.g. fabric, forge, adventure, tech).
    pub async fn tag_categories(&self) -> Result<Vec<Category>, CoreError> {
        let cats: Vec<Category> = self.http.get(format!("{API}/tag/category")).send().await?.error_for_status()?.json().await?;
        Ok(cats)
    }

    /// Release versions Modrinth knows about, newest first, down to 1.8.
    pub async fn game_versions(&self) -> Result<Vec<String>, CoreError> {
        let tags: Vec<GameVersion> = self.http.get(format!("{API}/tag/game_version")).send().await?.error_for_status()?.json().await?;
        Ok(release_versions(tags))
    }

    async fn project_title(&self, project_id: &str) -> Result<String, CoreError> {
        let p: Project = self.http.get(format!("{API}/project/{project_id}")).send().await?.error_for_status()?.json().await?;
        Ok(p.title)
    }

    async fn versions(&self, project_id: &str, inst: &InstanceConfig, kind: ProjectKind) -> Result<Vec<Version>, CoreError> {
        if !valid_project_id(project_id) { return Err(CoreError::InvalidProject) }
        let games = serde_json::to_string(&[&inst.mc_version])?;
        let mut req = self.http.get(format!("{API}/project/{project_id}/version")).query(&[("game_versions", games.as_str())]);
        if kind == ProjectKind::Mod {
            let loaders = serde_json::to_string(&compatible_loaders(inst.loader)?)?;
            req = req.query(&[("loaders", loaders.as_str())]);
        }
        Ok(req.send().await?.error_for_status()?.json().await?)
    }

    /// Every version of a project, newest first, including betas and alphas. With an instance the list is
    /// limited to versions that fit its Minecraft version and loader; without one (modpacks) it is complete.
    pub async fn list_versions(&self, project_id: &str, scope: Option<(&InstanceConfig, ProjectKind)>) -> Result<Vec<VersionInfo>, CoreError> {
        let versions: Vec<Version> = match scope {
            Some((inst, kind)) => self.versions(project_id, inst, kind).await?,
            None => {
                if !valid_project_id(project_id) { return Err(CoreError::InvalidProject) }
                self.http.get(format!("{API}/project/{project_id}/version")).send().await?.error_for_status()?.json().await?
            }
        };
        Ok(versions.iter().map(VersionInfo::from).collect())
    }

    /// The project's page: description, categories and totals.
    pub async fn project_details(&self, project_id: &str) -> Result<ProjectDetails, CoreError> {
        if !valid_project_id(project_id) { return Err(CoreError::InvalidProject) }
        Ok(self.http.get(format!("{API}/project/{project_id}")).send().await?.error_for_status()?.json().await?)
    }

    /// Looks at the files in an instance's mods, resourcepacks and shaderpacks folders and adds the ones the
    /// installed list does not know yet (for example everything a modpack put there). Files are identified
    /// on Modrinth by their checksum; unknown files are kept under their file name so they show up and can be removed.
    pub async fn scan_instance(&self, store: &InstanceStore, id: &str) -> Result<ScanReport, CoreError> {
        let idir = store.instance_dir(id)?;
        let mut manifest = Manifest::load(&idir)?;
        let known: HashSet<String> = manifest.items.iter().map(|i| format!("{}/{}", i.kind.folder(), i.filename)).collect();
        let dir2 = idir.clone();
        let found: Vec<Found> = tokio::task::spawn_blocking(move || -> Result<Vec<Found>, CoreError> {
            let mut out = vec![];
            for (kind, filename) in untracked_files(&dir2, &known) {
                let path: PathBuf = content_dir(&dir2, kind).join(&filename);
                let (sha1, sha512) = hash_file(&path)?;
                out.push(Found { kind, filename, sha1, sha512 });
            }
            Ok(out)
        }).await.map_err(|e| CoreError::Launcher(format!("internal error: {e}")))??;
        if found.is_empty() { return Ok(ScanReport::default()) }

        let hashes: Vec<&str> = found.iter().map(|f| f.sha1.as_str()).collect();
        let matched: HashMap<String, Version> = self.http.post(format!("{API}/version_files"))
            .json(&serde_json::json!({ "hashes": hashes, "algorithm": "sha1" }))
            .send().await?.error_for_status()?.json().await?;
        let mut ids: Vec<&str> = matched.values().map(|v| v.project_id.as_str()).filter(|p| valid_project_id(p)).collect();
        ids.sort_unstable();
        ids.dedup();
        let mut titles: HashMap<String, String> = HashMap::new();
        for chunk in ids.chunks(100) {
            let list: Vec<ProjectTitle> = self.http.get(format!("{API}/projects"))
                .query(&[("ids", serde_json::to_string(chunk)?)]).send().await?.error_for_status()?.json().await?;
            titles.extend(list.into_iter().map(|p| (p.id, p.title)));
        }

        let mut report = ScanReport::default();
        for f in found {
            let stem = f.filename.rsplit_once('.').map(|(s, _)| s).unwrap_or(&f.filename).to_string();
            let item = match matched.get(&f.sha1) {
                Some(v) if valid_project_id(&v.project_id) => {
                    if manifest.items.iter().any(|i| i.project_id == v.project_id) { continue }
                    report.recognized += 1;
                    InstalledMod {
                        project_id: v.project_id.clone(), version_id: v.id.clone(),
                        title: titles.get(&v.project_id).cloned().unwrap_or(stem),
                        version_number: v.version_number.clone(), kind: f.kind, filename: f.filename, sha512: f.sha512, requires: required_deps(v),
                    }
                }
                _ => {
                    report.unknown += 1;
                    InstalledMod {
                        project_id: format!("local-{}", &f.sha1[..12]), version_id: String::new(), title: stem,
                        version_number: String::new(), kind: f.kind, filename: f.filename, sha512: f.sha512, requires: vec![],
                    }
                }
            };
            manifest.items.push(item);
            report.added += 1;
        }
        manifest.save(&idir)?;
        Ok(report)
    }

    /// Looks up one exact version and checks it belongs to the project and fits the instance.
    async fn pinned_version(&self, version_id: &str, project_id: &str, inst: &InstanceConfig, kind: ProjectKind) -> Result<Version, CoreError> {
        let v = self.version_by_id(version_id).await?;
        if v.project_id != project_id { return Err(CoreError::Unsupported("That version belongs to a different project.".into())) }
        let loaders: Vec<&str> = if kind == ProjectKind::Mod { compatible_loaders(inst.loader)? } else { vec![] };
        if !is_compatible(&v, &inst.mc_version, &loaders) {
            return Err(CoreError::Unsupported(format!("That version does not support Minecraft {} with this instance's loader.", inst.mc_version)));
        }
        Ok(v)
    }

    /// Streams the file to `<name>.part`, hashes while writing, and only keeps it if the SHA-512 matches.
    async fn download(&self, file: &VersionFile, dir: &Path, filename: &str) -> Result<String, CoreError> {
        fs::create_dir_all(dir)?;
        let part = dir.join(format!("{filename}.part"));
        let mut resp = self.http.get(&file.url).send().await?.error_for_status()?;
        let mut hasher = Sha512::new();
        {
            let mut out = fs::File::create(&part)?;
            while let Some(chunk) = resp.chunk().await? {
                hasher.update(&chunk);
                out.write_all(&chunk)?;
            }
        }
        let actual = format!("{:x}", hasher.finalize());
        finalize_download(&part, &dir.join(filename), &actual, &file.hashes.sha512)?;
        Ok(actual)
    }

    /// Installs a project plus its required dependencies. Everything is resolved before the first
    /// download, so an incompatible dependency fails the whole install instead of leaving half of it.
    pub async fn install(&self, store: &InstanceStore, inst: &InstanceConfig, project_id: &str, kind: ProjectKind) -> Result<Vec<InstalledMod>, CoreError> {
        self.install_version(store, inst, project_id, kind, None).await
    }

    /// Like `install`, but the project itself is installed at the exact version the player chose.
    pub async fn install_version(&self, store: &InstanceStore, inst: &InstanceConfig, project_id: &str, kind: ProjectKind, version_id: Option<&str>) -> Result<Vec<InstalledMod>, CoreError> {
        let idir = store.instance_dir(&inst.id)?;
        let mut manifest = Manifest::load(&idir)?;
        if manifest.items.iter().any(|i| i.project_id == project_id) { return Err(CoreError::AlreadyInstalled) }

        let loaders: Vec<&str> = if kind == ProjectKind::Mod { compatible_loaders(inst.loader)? } else { vec![] };
        let mut plan: Vec<(String, Version, Vec<String>)> = vec![];
        let mut seen: HashSet<String> = HashSet::new();
        let root_pin = match version_id { Some(vid) => Some(self.pinned_version(vid, project_id, inst, kind).await?), None => None };
        let mut queue: Vec<(String, Option<Version>)> = vec![(project_id.to_string(), root_pin)];
        while let Some((pid, pinned)) = queue.pop() {
            if !seen.insert(pid.clone()) { continue }
            if manifest.items.iter().any(|i| i.project_id == pid) { continue }
            if seen.len() > MAX_PROJECTS_PER_INSTALL { return Err(CoreError::Unsupported("This install needs too many dependencies.".into())) }
            // A dependency may name an exact version; use it when it fits this instance, otherwise the newest that does.
            let v = match pinned.filter(|p| is_compatible(p, &inst.mc_version, &loaders)) {
                Some(p) => p,
                None => {
                    let versions = self.versions(&pid, inst, kind).await?;
                    match pick_version(&versions) {
                        Some(v) => v.clone(),
                        None => {
                            let title = self.project_title(&pid).await.unwrap_or_else(|_| pid.clone());
                            return Err(CoreError::NoCompatibleVersion(title));
                        }
                    }
                }
            };
            for d in v.dependencies.iter().filter(|d| d.dependency_type == "incompatible") {
                if let Some(other) = d.project_id.as_ref().and_then(|p| manifest.items.iter().find(|i| &i.project_id == p)) {
                    return Err(CoreError::Unsupported(format!("This mod is not compatible with {}, which is already installed.", other.title)));
                }
            }
            let mut requires = vec![];
            if kind == ProjectKind::Mod {
                for (dep_pid, dep_pinned) in self.required_refs(&v).await? {
                    requires.push(dep_pid.clone());
                    queue.push((dep_pid, dep_pinned));
                }
            }
            plan.push((pid, v, requires));
        }

        let dir = content_dir(&idir, kind);
        let mut done = vec![];
        for (pid, v, requires) in plan {
            let file = pick_primary(&v).ok_or_else(|| CoreError::NoCompatibleVersion(pid.clone()))?;
            ensure_trusted_url(&file.url)?;
            let filename = safe_filename(&file.filename, kind)?;
            let title = self.project_title(&pid).await.unwrap_or_else(|_| pid.clone());
            let sha512 = self.download(file, &dir, &filename).await?;
            let rec = InstalledMod { project_id: pid, version_id: v.id.clone(), title, version_number: v.version_number.clone(), kind, filename, sha512, requires };
            manifest.items.push(rec.clone());
            manifest.save(&idir)?;
            done.push(rec);
        }
        Ok(done)
    }

    /// Installs a Modrinth modpack (.mrpack) into a brand-new instance. If anything fails the new
    /// instance is deleted again, so a broken download never leaves a half-installed pack behind.
    pub async fn install_modpack(&self, store: &InstanceStore, project_id: &str, version_id: Option<&str>) -> Result<InstanceConfig, CoreError> {
        if !valid_project_id(project_id) { return Err(CoreError::InvalidProject) }
        let title = self.project_title(project_id).await?;
        let v = match version_id {
            Some(vid) => {
                let v = self.version_by_id(vid).await?;
                if v.project_id != project_id { return Err(CoreError::Unsupported("That version belongs to a different modpack.".into())) }
                v
            }
            None => {
                let versions: Vec<Version> = self.http.get(format!("{API}/project/{project_id}/version"))
                    .send().await?.error_for_status()?.json().await?;
                pick_version(&versions).ok_or_else(|| CoreError::NoCompatibleVersion(title.clone()))?.clone()
            }
        };
        let file = pick_primary(&v).ok_or_else(|| CoreError::NoCompatibleVersion(title.clone()))?;
        ensure_trusted_url(&file.url)?;
        let filename = safe_name_with_ext(&file.filename, ".mrpack")?;
        let tmp = std::env::temp_dir().join(format!("blockmc-{}", v.id));
        fs::create_dir_all(&tmp)?;
        let result = self.install_pack_file(store, &title, file, &tmp, &filename).await;
        let _ = fs::remove_dir_all(&tmp);
        result
    }

    async fn install_pack_file(&self, store: &InstanceStore, title: &str, file: &VersionFile, tmp: &Path, filename: &str) -> Result<InstanceConfig, CoreError> {
        self.download(file, tmp, filename).await?;
        let pack = tmp.join(filename);
        let index = modpack::read_index(&pack)?;
        let (mc, loader) = modpack::target(&index)?;
        let inst = store.create(title, &mc, loader)?;
        match self.fill_instance(store, &inst, &index, &pack).await {
            Ok(()) => Ok(inst),
            Err(e) => { let _ = store.delete(&inst.id); Err(e) }
        }
    }

    async fn fill_instance(&self, store: &InstanceStore, inst: &InstanceConfig, index: &modpack::Index, pack: &Path) -> Result<(), CoreError> {
        let mc_dir = store.instance_dir(&inst.id)?.join("minecraft");
        for f in &index.files {
            if f.env.as_ref().map(|e| e.client == "unsupported").unwrap_or(false) { continue }
            let rel = modpack::safe_rel_path(&f.path)?;
            let url = f.downloads.iter().find(|u| modpack::trusted_pack_url(u))
                .ok_or_else(|| CoreError::UntrustedUrl(f.downloads.first().cloned().unwrap_or_default()))?;
            let dest = mc_dir.join(&rel);
            let dir = dest.parent().ok_or_else(|| CoreError::UnsafeFilename(f.path.clone()))?;
            let name = dest.file_name().and_then(|n| n.to_str()).ok_or_else(|| CoreError::UnsafeFilename(f.path.clone()))?;
            let vf = VersionFile { hashes: FileHashes { sha512: f.hashes.sha512.clone() }, url: url.clone(), filename: name.to_string(), primary: true };
            self.download(&vf, dir, name).await?;
        }
        modpack::extract_overrides(pack, &mc_dir)
    }

    async fn version_by_id(&self, id: &str) -> Result<Version, CoreError> {
        if !valid_project_id(id) { return Err(CoreError::InvalidProject) }
        Ok(self.http.get(format!("{API}/version/{id}")).send().await?.error_for_status()?.json().await?)
    }

    /// Required dependencies of a version as (project id, exact version if the author pinned one).
    async fn required_refs(&self, v: &Version) -> Result<Vec<(String, Option<Version>)>, CoreError> {
        let mut out: Vec<(String, Option<Version>)> = vec![];
        for d in v.dependencies.iter().filter(|d| d.dependency_type == "required") {
            match (&d.project_id, &d.version_id) {
                (Some(p), Some(vid)) => out.push((p.clone(), self.version_by_id(vid).await.ok())),
                (Some(p), None) => out.push((p.clone(), None)),
                (None, Some(vid)) => { let pv = self.version_by_id(vid).await?; out.push((pv.project_id.clone(), Some(pv))) }
                (None, None) => {}
            }
        }
        Ok(out)
    }

    /// Looks at every installed mod, finds its required dependencies on Modrinth and installs any that are missing.
    pub async fn repair_dependencies(&self, store: &InstanceStore, inst: &InstanceConfig) -> Result<Vec<InstalledMod>, CoreError> {
        let idir = store.instance_dir(&inst.id)?;
        let items: Vec<InstalledMod> = Manifest::load(&idir)?.items.into_iter().filter(|i| i.kind == ProjectKind::Mod).collect();
        let mut added = vec![];
        for item in items {
            let Ok(v) = self.version_by_id(&item.version_id).await else { continue };
            let Ok(refs) = self.required_refs(&v).await else { continue };
            let ids: Vec<String> = refs.into_iter().map(|(p, _)| p).collect();
            let mut m = Manifest::load(&idir)?;
            if let Some(x) = m.items.iter_mut().find(|x| x.project_id == item.project_id) { x.requires = ids.clone(); }
            m.save(&idir)?;
            for dep in ids {
                match self.install(store, inst, &dep, ProjectKind::Mod).await {
                    Ok(mut r) => added.append(&mut r),
                    Err(CoreError::AlreadyInstalled) => {}
                    Err(e) => return Err(e),
                }
            }
        }
        Ok(added)
    }

    pub async fn check_updates(&self, store: &InstanceStore, inst: &InstanceConfig) -> Result<Vec<UpdateInfo>, CoreError> {
        let idir = store.instance_dir(&inst.id)?;
        let mut out = vec![];
        for item in Manifest::load(&idir)?.items {
            let Ok(versions) = self.versions(&item.project_id, inst, item.kind).await else { continue };
            if let Some(v) = pick_version(&versions) {
                if v.id != item.version_id {
                    out.push(UpdateInfo { project_id: item.project_id.clone(), title: item.title.clone(), current: item.version_number.clone(), latest: v.version_number.clone() });
                }
            }
        }
        Ok(out)
    }

    pub async fn update(&self, store: &InstanceStore, inst: &InstanceConfig, project_id: &str) -> Result<(), CoreError> {
        self.change_version(store, inst, project_id, None).await
    }

    /// Switches an installed project to the newest version (`None`) or to any version the player picks,
    /// older ones included, so a mod can be rolled back too.
    pub async fn change_version(&self, store: &InstanceStore, inst: &InstanceConfig, project_id: &str, version_id: Option<&str>) -> Result<(), CoreError> {
        let idir = store.instance_dir(&inst.id)?;
        let mut manifest = Manifest::load(&idir)?;
        let pos = manifest.items.iter().position(|i| i.project_id == project_id).ok_or(CoreError::NotFound)?;
        let old = manifest.items[pos].clone();
        let v = match version_id {
            Some(vid) => self.pinned_version(vid, project_id, inst, old.kind).await?,
            None => {
                let versions = self.versions(project_id, inst, old.kind).await?;
                pick_version(&versions).ok_or_else(|| CoreError::NoCompatibleVersion(old.title.clone()))?.clone()
            }
        };
        if v.id == old.version_id { return Ok(()) }
        let file = pick_primary(&v).ok_or_else(|| CoreError::NoCompatibleVersion(old.title.clone()))?;
        ensure_trusted_url(&file.url)?;
        let filename = safe_filename(&file.filename, old.kind)?;
        let dir = content_dir(&idir, old.kind);
        let sha512 = self.download(file, &dir, &filename).await?;
        if filename != old.filename {
            let old_file = dir.join(safe_filename(&old.filename, old.kind)?);
            if old_file.exists() { fs::remove_file(old_file)?; }
        }
        let requires: Vec<String> = if old.kind == ProjectKind::Mod {
            self.required_refs(&v).await.unwrap_or_default().into_iter().map(|(p, _)| p).collect()
        } else { vec![] };
        manifest.items[pos] = InstalledMod { version_id: v.id, version_number: v.version_number, filename, sha512, requires: requires.clone(), ..old };
        manifest.save(&idir)?;
        // A newer version may need libraries the old one didn't.
        if old.kind == ProjectKind::Mod {
            for dep in requires {
                match self.install(store, inst, &dep, ProjectKind::Mod).await {
                    Ok(_) | Err(CoreError::AlreadyInstalled) => {}
                    Err(e) => return Err(e),
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod scan_tests {
    use super::*;

    #[test]
    fn hashes_match_known_values() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("abc.jar");
        fs::write(&p, "abc").unwrap();
        let (sha1, sha512) = hash_file(&p).unwrap();
        assert_eq!(sha1, "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert!(sha512.starts_with("ddaf35a193617aba"));
    }

    #[test]
    fn finds_only_unknown_content_files() {
        let t = tempfile::tempdir().unwrap();
        let mc = t.path().join("minecraft");
        for (dir, file) in [("mods", "known.jar"), ("mods", "new.jar"), ("mods", "notes.txt"), ("mods", "bad..name.jar"), ("resourcepacks", "pack.zip"), ("shaderpacks", "sh.zip")] {
            fs::create_dir_all(mc.join(dir)).unwrap();
            fs::write(mc.join(dir).join(file), "x").unwrap();
        }
        let known: HashSet<String> = ["mods/known.jar".to_string()].into();
        let got = untracked_files(t.path(), &known);
        assert_eq!(got, vec![(ProjectKind::Mod, "new.jar".to_string()), (ProjectKind::Resourcepack, "pack.zip".to_string()), (ProjectKind::Shader, "sh.zip".to_string())]);
    }

    #[test]
    fn parses_project_page_json() {
        let d: ProjectDetails = serde_json::from_str(r##"{"id":"P1","slug":"all-the-mods","title":"All the Mods","description":"short","body":"# Hi\nlong text",
            "icon_url":"https://cdn.modrinth.com/i.png","downloads":5,"followers":2,"categories":["adventure"],"game_versions":["1.19.2","26.3"],"loaders":["fabric","forge"],"project_type":"modpack"}"##).unwrap();
        assert_eq!((d.title.as_str(), d.loaders.len(), d.game_versions[1].as_str()), ("All the Mods", 2, "26.3"));
        assert!(d.body.starts_with("# Hi"));
    }
}
