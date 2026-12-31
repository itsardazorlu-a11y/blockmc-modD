import { t } from "../i18n";
import { useEffect, useState } from "react";
import { api, Category, Hit } from "../api";
import ProjectDetail from "../components/ProjectDetail";
import Browse from "../components/Browse";

export default function Discover({ onInstalled }: { onInstalled: () => void }) {
  const [versions, setVersions] = useState<string[]>([]);
  const [categories, setCategories] = useState<Category[]>([]);
  const [mc, setMc] = useState("");
  const [loader, setLoader] = useState("");
  const [cat, setCat] = useState<string[]>([]);
  const [busy, setBusy] = useState("");
  const [note, setNote] = useState("");
  const [error, setError] = useState("");
  const [picking, setPicking] = useState<{ hit: Hit; tab: "about" | "download" } | null>(null);

  useEffect(() => { api.gameVersions().then(setVersions).catch(() => setVersions([])); }, []);
  useEffect(() => { api.tagCategories().then(setCategories).catch(() => setCategories([])); }, []);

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

  return (
    <>

      <div className="head"><h1>{t("Discover modpacks")}</h1></div>
      {note && <div className="banner ok">{note} <button className="btn" onClick={onInstalled}>{t("Open Library")}</button></div>}
      {error && <p className="err">{error}</p>}
      {busy && <div className="banner">{t("Installing… large packs can take several minutes. Keep this window open.")}</div>}
      {picking && <ProjectDetail project={picking.hit} instanceId={null} kind={null} startTab={picking.tab} confirmLabel={t("Install this version")}
        onClose={() => setPicking(null)}
        onPick={(v) => { const h = picking.hit; setPicking(null); install(h, v.id); }} />}
      <Browse
        hint={t("Search modpacks")}
        extraKey={`${mc}|${loader}|${cat.sort().join(",")}`}
        fetchPage={(q, s, o, l) => api.searchModpacks(q, s, o, l, mc || null, loader || null, cat.length ? cat : null)}
        filters={
          <div className="toolbar">

            <label className="lab">{t("Minecraft version")}
              <select className="field" value={mc} onChange={(e) => setMc(e.target.value)}>

                <option value="">{t("Any version")}</option>{versions.map((v) => <option key={v} value={v}>{v}</option>)}
              </select></label>
            <label className="lab">{t("Loader")}
              <select className="field" value={loader} onChange={(e) => setLoader(e.target.value)}>

                <option value="">{t("Any loader")}</option><option value="fabric">Fabric</option><option value="forge">Forge</option>
                <option value="neoforge">NeoForge</option><option value="quilt">Quilt</option>
              </select></label>
            <div className="lab" style={{ minWidth: 140, display: "flex", flexDirection: "column", gap: 6 }}>
              <span style={{ fontSize: 13, color: "var(--muted)" }}>{t("Categories")}</span>
              <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
                {categories.map((c) => (
                  <button key={c.category} type="button" aria-pressed={cat.includes(c.category)} onClick={() => toggleCat(c.category)} style={{ padding: "6px 10px", borderRadius: 6, fontSize: 12, border: "1px solid var(--line)", background: cat.includes(c.category) ? "var(--accent-soft)" : "var(--card)", color: cat.includes(c.category) ? "var(--accent)" : "var(--muted)" }}>
                    {c.title}
                  </button>
                ))}
              </div>
            </div>
          </div>
        }
        onOpen={(h) => setPicking({ hit: h, tab: "about" })}
        action={(h) => <button className="btn primary" disabled={!!busy} onClick={() => setPicking({ hit: h, tab: "download" })}>{busy === h.project_id ? t("Installing…") : t("Install")}</button>}
      />
    </>
  );
}
