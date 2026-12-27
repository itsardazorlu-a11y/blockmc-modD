import { t } from "../i18n";
import { useEffect, useMemo, useState } from "react";
import DOMPurify from "dompurify";
import { marked } from "marked";
import { api, Kind, ProjectDetails, VersionInfo } from "../api";
import { fmt } from "./HitCard";

// Descriptions are written by strangers: keep only safe HTML, and only images from Modrinth's own CDN.
DOMPurify.addHook("afterSanitizeAttributes", (node) => {
  if (node.tagName === "IMG" && !(node.getAttribute("src") ?? "").startsWith("https://cdn.modrinth.com/")) node.remove();
  if (node.tagName === "A") node.setAttribute("rel", "noopener noreferrer");
});

const TYPE_LABEL: Record<string, string> = { release: "Release", beta: "Beta", alpha: "Alpha" };
const LOADER_LABEL: Record<string, string> = { fabric: "Fabric", forge: "Forge", neoforge: "NeoForge", quilt: "Quilt", vanilla: "Vanilla" };
const loaderName = (l: string) => LOADER_LABEL[l] ?? l.charAt(0).toUpperCase() + l.slice(1);

function mcKey(v: string): number[] | null {
  const m = /^(\d+)\.(\d+)(?:\.(\d+))?$/.exec(v);
  return m ? [+m[1], +m[2], +(m[3] ?? 0)] : null;
}
/** Newest Minecraft version first; snapshots and odd names go last. */
/** Newest Minecraft version first; snapshots and odd names go last. */
function byNewest(a: string, b: string): number {
  const x = mcKey(a), y = mcKey(b);
  if (x && y) { for (let i = 0; i < 3; i++) if (x[i] !== y[i]) return y[i] - x[i]; return 0; }
  if (x) return -1;
  if (y) return 1;
  return b.localeCompare(a);
}
const games = (v: VersionInfo) => v.game_versions.length <= 4 ? v.game_versions.join(", ") : `${v.game_versions.slice(0, 4).join(", ")} +${v.game_versions.length - 4}`;

export interface ProjectRef { project_id: string; title: string; icon_url?: string | null }

/** A Modrinth-style project page: description, plus a download chooser for loader, Minecraft version and project version. */
/** A Modrinth-style project page: description, plus a download chooser for loader, Minecraft version and project version. */
export default function ProjectDetail({ project, instanceId, kind, currentId, startTab, confirmLabel, onPick, onClose }: {
  project: ProjectRef;
  /** Set when installing into an instance: only versions that fit that instance are listed. */
  /** Set when installing into an instance: only versions that fit that instance are listed. */
  instanceId: string | null;
  kind: Kind | null;
  currentId?: string;
  startTab: "about" | "download";
  confirmLabel: string;
  onPick: (v: VersionInfo) => void;
  onClose: () => void;
}) {
  const [tab, setTab] = useState(startTab);
  const [details, setDetails] = useState<ProjectDetails | null>(null);
  const [list, setList] = useState<VersionInfo[] | null>(null);
  const [error, setError] = useState("");
  const [gv, setGv] = useState("");
  const [loader, setLoader] = useState("");
  const [pre, setPre] = useState(true);
  const [sel, setSel] = useState("");

  useEffect(() => {
    let alive = true;
    api.projectDetails(project.project_id).then((d) => alive && setDetails(d)).catch(() => {});
    api.projectVersions(project.project_id, instanceId, kind).then((v) => alive && setList(v)).catch((e) => alive && setError(String(e)));
    return () => { alive = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const gameOptions = useMemo(() => [...new Set((list ?? []).flatMap((v) => v.game_versions))].sort(byNewest), [list]);
  const loaderOptions = useMemo(() => [...new Set((list ?? []).flatMap((v) => v.loaders))].sort(), [list]);
  const shown = useMemo(() => (list ?? []).filter((v) =>
    (!gv || v.game_versions.includes(gv)) && (!loader || v.loaders.includes(loader)) && (pre || v.version_type === "release" || v.id === currentId)), [list, gv, loader, pre, currentId]);
  const latestRelease = useMemo(() => shown.find((v) => v.version_type === "release")?.id, [shown]);

  // Keep a sensible selection whenever the filters change: the installed one, else the newest release.
  useEffect(() => {
    if (shown.some((v) => v.id === sel)) return;
    setSel(shown.find((v) => v.id === currentId)?.id ?? shown.find((v) => v.version_type === "release")?.id ?? shown[0]?.id ?? "");
  }, [shown, sel, currentId]);

  const chosen = shown.find((v) => v.id === sel);
  const html = useMemo(() => details ? DOMPurify.sanitize(marked.parse(details.body || details.description, { async: false }) as string, { FORBID_TAGS: ["style", "form", "input", "button", "iframe"] }) : "", [details]);
  const icon = details?.icon_url ?? project.icon_url;

  return (
    <div className="scrim" onClick={onClose}>

      <div className="modal wide project" role="dialog" aria-modal="true" aria-label={project.title} onClick={(e) => e.stopPropagation()}>

        <div className="phead">

          {icon ? <img className="icon big" src={icon} alt="" /> : <div className="icon big">{project.title.charAt(0).toUpperCase()}</div>}
          <div className="grow">

            <h2>{details?.title ?? project.title}</h2>
            {details && <p className="meta">{details.description}</p>}
            {details && <div className="tags">{details.categories.slice(0, 6).map((c) => <span className="tag" key={c}>{c}</span>)}<span className="meta">⬇ {fmt(details.downloads)} · ♥ {fmt(details.followers)}</span></div>}
          </div>
          <button className="btn" aria-label={t("Close")} onClick={onClose}>✕</button>
        </div>
        <div className="ptabs" role="tablist">

          <button role="tab" aria-selected={tab === "about"} className="ptab" onClick={() => setTab("about")}>{t("About")}</button>
          <button role="tab" aria-selected={tab === "download"} className="ptab" onClick={() => setTab("download")}>{currentId ? t("Change version") : t("Download")}</button>
        </div>

        {tab === "about" ? (
          <>

            <div className="md" onClick={(e) => { const a = (e.target as HTMLElement).closest("a"); if (a) { e.preventDefault(); const h = a.getAttribute("href") ?? ""; if (h.startsWith("https://")) api.openLink(h).catch(() => {}); } }}
              dangerouslySetInnerHTML={{ __html: html }} />
            {!details && <p className="meta">{t("Loading description…")}</p>}
            <div className="row"><button className="btn" onClick={onClose}>{t("Close")}</button><button className="btn primary" onClick={() => setTab("download")}>{currentId ? t("Change version") : t("Download")}</button></div>
          </>
        ) : (
          <>

            <h3 style={{ margin: "4px 0" }}>{currentId ? t("Change") : t("Download")} {project.title}</h3>
            {error && <p className="err">{error}</p>}
            {!list && !error && <p className="meta">{t("Loading versions…")}</p>}
            {list && list.length === 0 && <p className="meta">{t("No versions are available")}{instanceId ? t(" for this instance") : ""}.</p>}
            {list && list.length > 0 && (
              <>

                <div className="chooser">

                  <label className="lab">{t("Minecraft version")}
                    <select className="field" value={gv} onChange={(e) => setGv(e.target.value)}>

                      <option value="">{t("Select game version (any)")}</option>
                      {gameOptions.map((g) => <option key={g} value={g}>{g}</option>)}
                    </select></label>
                  <label className="lab">{t("Loader")}
                    <select className="field" value={loader} onChange={(e) => setLoader(e.target.value)}>

                      <option value="">{t("Any loader")}</option>
                      {loaderOptions.map((l) => <option key={l} value={l}>{loaderName(l)}</option>)}
                    </select></label>
                </div>
                <label className="lab" style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>

                  <input type="checkbox" checked={pre} onChange={(e) => setPre(e.target.checked)} />{" "}{t("Show beta and alpha versions")}</label>
                {shown.length === 0 && <p className="meta">{t("No version matches this Minecraft version and loader. Try another combination.")}</p>}
                <div className="vrows" role="listbox" aria-label={t("Versions")}>

                  {shown.map((v) => (
                    <button key={v.id} role="option" aria-selected={sel === v.id} className="vrow" onClick={() => setSel(v.id)} onDoubleClick={() => onPick(v)}>

                      <span className="vtop">

                        <strong>{v.version_number || v.name}</strong>
                        <span className={`vt vt-${v.version_type}`}>{TYPE_LABEL[v.version_type] ?? v.version_type}</span>
                        {v.id === latestRelease && <span className="vt vt-latest">{t("Latest release")}</span>}
                        {v.id === currentId && <span className="vt vt-now">{t("Installed")}</span>}
                      </span>
                      <span className="meta">{v.name && v.name !== v.version_number ? `${v.name} · ` : ""}Minecraft {games(v)} · {v.loaders.map(loaderName).join(", ") || t("any loader")} · {v.date_published ? new Date(v.date_published).toLocaleDateString() : ""}</span>
                    </button>
                  ))}
                </div>
                {chosen && chosen.version_type !== "release" && <p className="meta">{t("This is a")}{" "}{chosen.version_type}{" "}{t("version. It may be unfinished or have bugs.")}</p>}
              </>
            )}
            <div className="row">

              <button className="btn" onClick={onClose}>{t("Cancel")}</button>
              <button className="btn primary" disabled={!chosen || chosen.id === currentId} onClick={() => chosen && onPick(chosen)}>{confirmLabel}</button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
