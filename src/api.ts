import { invoke } from "@tauri-apps/api/core";

export type Loader = "vanilla" | "fabric" | "forge" | "neoforge" | "quilt";
export type Kind = "mod" | "resourcepack" | "shader";
export interface Instance { id: string; name: string; mc_version: string; loader: Loader; loader_version: string | null }
export interface Hit { project_id: string; title: string; description: string; icon_url: string | null; downloads: number; follows: number; author: string; categories: string[]; date_modified?: string | null; client_side?: string | null; server_side?: string | null }
export interface SearchPage { hits: Hit[]; total_hits: number }
export interface InstalledMod { project_id: string; version_id: string; title: string; version_number: string; kind: Kind; filename: string; sha512: string; requires: string[] }
export interface VersionInfo { id: string; name: string; version_number: string; version_type: string; game_versions: string[]; loaders: string[]; date_published: string; filename: string | null }
export interface ProjectDetails { id: string; slug: string; title: string; description: string; body: string; icon_url: string | null; downloads: number; followers: number; categories: string[]; game_versions: string[]; loaders: string[]; project_type: string }
export interface ScanReport { added: number; recognized: number; unknown: number }
export interface UpdateInfo { project_id: string; title: string; current: string; latest: string }
export type InstallStatus = { state: "missing" | "installing" | "ready" } | { state: "failed"; error: string };
export interface InstallProgress { instance_id: string; stage: string; file: string; done_bytes: number; total_bytes: number; files_done: number; files_total: number; speed_bps: number; eta_secs: number | null }
export interface Account { username: string; uuid: string; auth_type?: string; access_token?: string | null }
export interface JavaInstall { path: string; version: string; major: number; is_64bit: boolean }
export interface JavaReport { installs: JavaInstall[]; message: string | null; manual: string[]; default: string | null }
export interface AccountList { active: string | null; accounts: Account[] }
export interface InstanceSettings { memory_mb: number | null; java_path: string | null; jvm_args: string; width: number | null; height: number | null; fullscreen: boolean }
export interface Category { icon?: string | null; name: string; project_type: string; header: string }
export type Fetcher = (query: string, sort: string, offset: number, limit: number) => Promise<SearchPage>;

export const api = {
  list: () => invoke<Instance[]>("list_instances"),
  create: (name: string, mcVersion: string, loader: Loader) => invoke<Instance>("create_instance", { name, mcVersion, loader }),
  rename: (id: string, name: string) => invoke<Instance>("rename_instance", { id, name }),
  duplicate: (id: string) => invoke<Instance>("duplicate_instance", { id }),
  remove: (id: string) => invoke<void>("delete_instance", { id }),
  gameVersions: () => invoke<string[]>("game_versions"),
  search: (instanceId: string, kind: Kind, query: string, sort: string, offset: number, limit: number) =>
    invoke<SearchPage>("search_mods", { instanceId, kind, query, sort, offset, limit }),
  searchModpacks: (query: string, sort: string, offset: number, limit: number, mcVersion: string | null, loader: string | null, categories: string[] | null, environments: string[] | null = null) =>
    invoke<SearchPage>("search_modpacks", { query, sort, offset, limit, mcVersion, loader, categories, environments }),
  tagCategories: () => invoke<Category[]>("tag_categories"),
  installModpack: (projectId: string, versionId?: string) => invoke<Instance>("install_modpack", { projectId, versionId: versionId ?? null }),
  projectDetails: (projectId: string) => invoke<ProjectDetails>("project_details", { projectId }),
  scanInstance: (instanceId: string) => invoke<ScanReport>("scan_instance", { instanceId }),
  openLink: (url: string) => invoke<void>("open_link", { url }),
  projectVersions: (projectId: string, instanceId: string | null, kind: Kind | null) => invoke<VersionInfo[]>("project_versions", { projectId, instanceId, kind }),
  setVersion: (instanceId: string, projectId: string, versionId: string) => invoke<void>("set_project_version", { instanceId, projectId, versionId }),
  install: (instanceId: string, projectId: string, kind: Kind, versionId?: string) => invoke<InstalledMod[]>("install_project", { instanceId, projectId, kind, versionId: versionId ?? null }),
  installed: (instanceId: string) => invoke<InstalledMod[]>("list_installed", { instanceId }),
  repairDeps: (instanceId: string) => invoke<InstalledMod[]>("repair_dependencies", { instanceId }),
  dependents: (instanceId: string, projectId: string) => invoke<string[]>("dependents", { instanceId, projectId }),
  uninstall: (instanceId: string, projectId: string) => invoke<void>("remove_installed", { instanceId, projectId }),
  checkUpdates: (instanceId: string) => invoke<UpdateInfo[]>("check_updates", { instanceId }),
  update: (instanceId: string, projectId: string) => invoke<void>("update_project", { instanceId, projectId }),
  installInstance: (id: string) => invoke<void>("install_instance", { id }),
  installStates: () => invoke<Record<string, InstallStatus>>("install_states"),
  scanJava: () => invoke<JavaReport>("scan_java"),
  addJava: (path: string) => invoke<JavaInstall>("add_java", { path }),
  setDefaultJava: (path: string | null) => invoke<void>("set_default_java", { path }),
  requiredJava: (id: string) => invoke<number | null>("required_java", { id }),
  removeJava: (path: string) => invoke<void>("remove_java", { path }),
  account: () => invoke<Account | null>("get_account"),
  login: (name: string) => invoke<Account>("login_offline", { name }),
  elyLogin: (username: string, password: string) => invoke<Account>("ely_login", { username, password }),
  accounts: () => invoke<AccountList>("list_accounts"),
  switchAccount: (name: string) => invoke<Account>("switch_account", { name }),
  removeAccount: (name: string) => invoke<void>("remove_account", { name }),
  getSettings: (id: string) => invoke<InstanceSettings>("get_settings", { id }),
  saveSettings: (id: string, settings: InstanceSettings) => invoke<InstanceSettings>("save_settings", { id, settings }),
  logout: () => invoke<void>("logout"),
  play: (id: string) => invoke<void>("play", { id }),
  stopGame: (id: string) => invoke<void>("stop_game", { id }),
  runningGames: () => invoke<string[]>("running_games"),
  gameLogs: (id: string) => invoke<string[]>("game_logs", { id }),
  openLogsFolder: () => invoke<void>("open_logs_folder"),
  openFolder: (id: string) => invoke<void>("open_instance_folder", { id }),
  dataFolder: () => invoke<string>("data_folder"),
  openDataFolder: () => invoke<void>("open_data_folder"),
};

export const LOADERS: { id: Loader; label: string }[] = [
  { id: "vanilla", label: "Vanilla" }, { id: "fabric", label: "Fabric" }, { id: "forge", label: "Forge" },
  { id: "neoforge", label: "NeoForge" }, { id: "quilt", label: "Quilt" },
];
export const loaderLabel = (l: Loader) => LOADERS.find((x) => x.id === l)!.label;
export const checkForUpdate = () => invoke<string>("check_for_update");
