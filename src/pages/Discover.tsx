import { t } from "../i18n";
import { useEffect, useMemo, useState } from "react";
import { api, Category, Hit } from "../api";
import ProjectDetail from "../components/ProjectDetail";
import Browse from "../components/Browse";
import { ClientIcon, LoaderIcon, SearchIcon, ServerIcon } from "../components/icons";

const LOADERS = ["fabric", "forge", "neoforge", "quilt"];
const LOADER_LABEL: Record<string, string> = { fabric: "Fabric", forge: "Forge", neoforge: "NeoForge", quilt: "Quilt" };
const CAT_LABEL: Record<string, string> = {
  adventure: "Adventure",
  challenging: "Challenging",
  combat: "Combat",
  "kitchen-sink": "Kitchen sink",
  lightweight: "Lightweight",
  magic: "Magic",
  multiplayer: "Multiplayer",
  optimization: "Optimization",
  quests: "Quests",
  technology: "Technology",
};

function CategoryIcon({ cat }: { cat: Category }) {
  if (!cat.icon || !cat.icon.includes("<svg")) return <span className="cat-dot" />;
  return <span className="cat-svg" aria-hidden="true" dangerouslySetInnerHTML={{ __html: cat.icon }} />;
}

export default function Discover({ onInstalled }: { onInstalled: () => void }) {
  const [versions, setVersions] = useState<string[]>([]);
  const [categories, setCategories] = useState<Category[]>([]);
  const [mc, setMc] = useState("");
  const [loader, setLoader] = useState("");
  const [cat, setCat] = useState<string[]>([]);
  const [env, setEnv] = useState<string[]>([]);
  const [versionQuery, setVersionQuery] = useState("");
  const [showAllVersions, setShowAllVersions] = useState(false);
  const [busy, setBusy] = useState("");
  const [note, setNote] = useState("");
  const [error, setError] = useState("");
  const [picking, setPicking] = useState<{ hit: Hit; tab: "about" | "download" } | null>(null);

  useEffect(() => { api.gameVersions().then(setVersions).catch(() => setVersions([])); }, []);
  useEffect(() => {
    api.tagCategories()
      .then((all) => setCategories(all.filter((c) => c.project_type === "modpack" && c.header === "categories")))
      .catch(() => setCategories([]));
  }, []);

  const filteredVersions = useMemo(() => {
    const q = versionQuery.trim().toLowerCase();
    return q ? versions.filter((v) => v.toLowerCase().includes(q)) : versions;
  }, [versions, versionQuery]);
  const shownVersions = useMemo(() => {
    const base = showAllVersions ? filteredVersions : filteredVersions.slice(0, 6);
    return mc && !base.includes(mc) ? [mc, ...base] : base;
  }, [filteredVersions, showAllVersions, mc]);

  async function install(h: Hit, versionId?: string) {
    if (busy) return;
    setBusy(h.project_id); setError(""); setNote("");
    try { const inst = await api.installModpack(h.project_id, versionId); setNote(t("Installed \"{0}\" ({1}, {2}). Find it in your Library.", inst.name, inst.mc_version, inst.loader)); }
    catch (e) { setError(String(e)); }
    setBusy("");
  }

  const toggleCat = (c: string) => {
    setCat((prev) => prev.includes(c) ? prev.filter((x) => x !== c) : [...prev, c]);
  };
  const toggleEnv = (e: string) => {
    setEnv((prev) => prev.includes(e) ? prev.filter((x) => x !== e) : [...prev, e]);
  };

  const sidebar = (
    <>
      <section className="filter-card">
        <h3>{t("Game version")}</h3>
        <div className="filter-search">
          <SearchIcon size={15} />
          <input value={versionQuery} onChange={(e) => setVersionQuery(e.target.value)} placeholder={t("Search...")} aria-label={t("Search versions")} />
        </div>
        <div className="version-grid">
          {shownVersions.map((v) => (
            <button key={v} type="button" className="chip version-chip" aria-pressed={mc === v} onClick={() => setMc(mc === v ? "" : v)} title={v}>
              {v}
            </button>
          ))}
        </div>
        {filteredVersions.length > 6 && (
          <button type="button" className="link-btn" onClick={() => setShowAllVersions((x) => !x)}>
            {showAllVersions ? t("Less") : t("More")}
          </button>
        )}
      </section>

      <section className="filter-card">
        <h3>{t("Loader")}</h3>
        <div className="chips">
          {LOADERS.map((l) => (
            <button key={l} type="button" className="chip" aria-pressed={loader === l} onClick={() => setLoader(loader === l ? "" : l)}>
              <LoaderIcon loader={l} size={14} />
              {LOADER_LABEL[l]}
            </button>
          ))}
        </div>
      </section>

      <section className="filter-card">
        <h3>{t("Environment")}</h3>
        <div className="chips">
          <button type="button" className="chip" aria-pressed={env.includes("client")} onClick={() => toggleEnv("client")}>
            <ClientIcon size={14} />
            {t("Client")}
          </button>
          <button type="button" className="chip" aria-pressed={env.includes("server")} onClick={() => toggleEnv("server")}>
            <ServerIcon size={14} />
            {t("Server")}
          </button>
        </div>
      </section>

      {categories.length > 0 && (
        <section className="filter-card">
          <h3>{t("Category")}</h3>
          <div className="chips">
            {categories.map((c) => (
              <button key={c.name} type="button" className="chip" aria-pressed={cat.includes(c.name)} onClick={() => toggleCat(c.name)}>
                <CategoryIcon cat={c} />
                {t(CAT_LABEL[c.name] ?? c.name)}
              </button>
            ))}
          </div>
        </section>
      )}
    </>
  );

  return (
    <>
      <div className="head discover-head"><h1>{t("Discover modpacks")}</h1></div>
      {note && <div className="banner ok">{note} <button className="btn" onClick={onInstalled}>{t("Open Library")}</button></div>}
      {error && <p className="err">{error}</p>}
      {busy && <div className="banner">{t("Installing… large packs can take several minutes. Keep this window open.")}</div>}
      {picking && <ProjectDetail project={picking.hit} instanceId={null} kind={null} startTab={picking.tab} confirmLabel={t("Install this version")}
        onClose={() => setPicking(null)}
        onPick={(v) => { const h = picking.hit; setPicking(null); install(h, v.id); }} />}
      <Browse
        hint={t("Search modpacks...")}
        extraKey={`${mc}|${loader}|${cat.sort().join(",")}|${env.sort().join(",")}`}
        fetchPage={(q, s, o, l) => api.searchModpacks(q, s, o, l, mc || null, loader || null, cat.length ? cat : null, env.length ? env : null)}
        sidebar={sidebar}
        onOpen={(h) => setPicking({ hit: h, tab: "about" })}
        action={(h) => <button className="btn primary small" disabled={!!busy} onClick={() => setPicking({ hit: h, tab: "download" })}>{busy === h.project_id ? t("Installing…") : t("Install")}</button>}
      />
    </>
  );
}
