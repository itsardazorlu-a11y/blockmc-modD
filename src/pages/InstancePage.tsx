import { t } from "../i18n";
import { useCallback, useEffect, useState } from "react";
import { api, Hit, Instance, InstalledMod, Kind, loaderLabel, UpdateInfo } from "../api";
import Browse from "../components/Browse";
import { ConfirmDialog } from "../components/Dialogs";
import GameLog from "../components/GameLog";
import InstanceSettingsForm from "../components/InstanceSettingsForm";
import ProjectDetail from "../components/ProjectDetail";
import InstallBar from "../components/InstallBar";
import PlayButton from "../components/PlayButton";

type Tab = "installed" | "logs" | "settings" | Kind;
const TABS: { id: Tab; label: string }[] = [
  { id: "installed", label: "Installed" }, { id: "mod", label: "Mods" },
  { id: "resourcepack", label: "Resource packs" }, { id: "shader", label: "Shader packs" }, { id: "logs", label: "Logs" }, { id: "settings", label: "Settings" },
];

export default function InstancePage({ instance, onBack }: { instance: Instance; onBack: () => void }) {
  const [tab, setTab] = useState<Tab>("installed");
  const [installed, setInstalled] = useState<InstalledMod[]>([]);
  const [updates, setUpdates] = useState<UpdateInfo[]>([]);
  const [busy, setBusy] = useState<Set<string>>(new Set());
  const [note, setNote] = useState("");
  const [error, setError] = useState("");
  const [pick, setPick] = useState<{ type: "install"; hit: Hit; kind: Kind; tab: "about" | "download" } | { type: "change"; m: InstalledMod } | null>(null);
  const [confirm, setConfirm] = useState<{ m: InstalledMod; deps: string[] } | null>(null);

  const reload = useCallback(() => api.installed(instance.id).then(setInstalled).catch((e) => setError(String(e))), [instance.id]);
  useEffect(() => { reload(); }, [reload]);

  async function work(key: string, fn: () => Promise<string | void>) {
    setBusy((b) => new Set(b).add(key)); setError(""); setNote("");
    try { const msg = await fn(); if (msg) setNote(msg); await reload(); } catch (e) { setError(String(e)); }
    setBusy((b) => { const n = new Set(b); n.delete(key); return n; });
  }

  const updateAll = useCallback(async () => {
    const u = await api.checkUpdates(instance.id);
    setUpdates(u);
    const toUpdate = u.filter((x) => installed.some((m) => m.project_id === x.project_id));
    if (toUpdate.length === 0) { setNote(t("Everything is up to date.")); return; }
    // Only show "Update All" when there are 3+ mods to update (otherwise manual clicking is faster)
    if (toUpdate.length < 3) {
      setNote(t("{0} update(s) available — click individual Update buttons instead.", toUpdate.length));
      return;
    }
    setBusy((b) => new Set(b).add("updateall"));
    const msgs = await Promise.all(toUpdate.map((x) => api.update(instance.id, x.project_id)));
    setBusy((b) => { const n = new Set(b); n.delete("updateall"); return n; });
    setNote(t("{0} updated.", toUpdate.length));
    await reload();
  }, [instance.id, installed, api, setUpdates, setNote, reload]);
  const isInstalled = (id: string) => installed.some((i) => i.project_id === id);

  return (
    <>

      <div className="head">

        <button className="btn" onClick={onBack}>{t("← Back")}</button>
        <h1>{instance.name}</h1>
        <span className="tag">{instance.mc_version}</span><span className="tag">{loaderLabel(instance.loader)}</span>
        <PlayButton id={instance.id} onError={setError} />
        <button className="btn" onClick={() => api.openFolder(instance.id).catch((e) => setError(String(e)))}>{t("Open folder")}</button>
      </div>
      <div className="tabs" role="tablist">

        {TABS.map((x) => <button key={x.id} role="tab" aria-selected={tab === x.id} className="tab" onClick={() => setTab(x.id)}>{t(x.label)}</button>)}
      </div>
      <InstallBar id={instance.id} />
      {error && <p className="err">{error}</p>}
      {note && <p className="ok">{note}</p>}

      {pick && <ProjectDetail
        project={pick.type === "install" ? pick.hit : pick.m}
        instanceId={instance.id}
        kind={pick.type === "install" ? pick.kind : pick.m.kind}
        startTab={pick.type === "install" ? pick.tab : "download"}
        confirmLabel={pick.type === "install" ? t("Install this version") : t("Switch to this version")}
        currentId={pick.type === "change" ? pick.m.version_id : undefined}
        onClose={() => setPick(null)}
        onPick={(v) => {
          const p = pick; setPick(null);
          if (p.type === "install") {
            work(p.hit.project_id, async () => { const r = await api.install(instance.id, p.hit.project_id, p.kind, v.id); return r.length > 1 ? t("Installed {0} {1} and its required dependencies: {2}.", p.hit.title, v.version_number, r.slice(1).map((m) => m.title).join(", ")) : t("Installed {0} {1}.", p.hit.title, v.version_number); });
          } else {
            work(p.m.project_id, async () => { await api.setVersion(instance.id, p.m.project_id, v.id); setUpdates((x) => x.filter((u) => u.project_id !== p.m.project_id)); return t("{0} is now {1}.", p.m.title, v.version_number); });
          }
        }} />}
      {confirm && <ConfirmDialog title={t("Remove {0}?", confirm.m.title)} confirmLabel={t("Remove anyway")} danger
        message={t("{0} {1} this to work. Removing it may stop {2} from loading.", confirm.deps.join(", "), confirm.deps.length === 1 ? "needs" : "need", confirm.deps.length === 1 ? "that mod" : "those mods")}
        onCancel={() => setConfirm(null)}
        onConfirm={() => { const c = confirm; setConfirm(null); work(c.m.project_id, async () => { await api.uninstall(instance.id, c.m.project_id); return t("{0} removed.", c.m.title); }); }} />}
      {tab === "settings" ? <InstanceSettingsForm id={instance.id} /> : tab === "logs" ? <GameLog id={instance.id} /> : tab === "installed" ? (
        <>

          <div className="row" style={{ justifyContent: "flex-start", marginBottom: 16 }}>

            <button className="btn" disabled={busy.has("check") || installed.length === 0}
              onClick={() => work("check", async () => { const u = await api.checkUpdates(instance.id); setUpdates(u); return u.length ? t("{0} update(s) available.", u.length) : t("Everything is up to date."); })}>

              {busy.has("check") ? t("Checking…") : t("Check for updates")}
            </button>
            <button className="btn" disabled={busy.has("updateall") || installed.length === 0}
              onClick={updateAll}>

              {busy.has("updateall") ? t("Updating all…") : t("Update all")}
            </button>
            <button className="btn" disabled={busy.has("scan")}
              onClick={() => work("scan", async () => { const r = await api.scanInstance(instance.id); return r.added === 0 ? t("Scan finished. Nothing new: every file in the mods, resource packs and shader packs folders is already in the list.") : t("Scan finished: found {0} new file{1}. {2} recognised on Modrinth{3}.", r.added, r.added === 1 ? "" : "s", r.recognized, r.unknown ? t(", {0} not on Modrinth (listed by file name)", r.unknown) : ""); })}>

              {busy.has("scan") ? t("Scanning…") : t("Scan folders")}
            </button>
            <button className="btn" disabled={busy.has("deps") || installed.length === 0}
              onClick={() => work("deps", async () => { const r = await api.repairDeps(instance.id); return r.length ? t("Installed missing dependencies: {0}.", r.map((m) => m.title).join(", ")) : t("No missing dependencies. Everything these mods need is installed."); })}>

              {busy.has("deps") ? t("Checking…") : t("Fix missing dependencies")}
            </button>
          </div>
          {installed.length === 0 ? (
            <div className="empty"><h2>{t("Nothing installed")}</h2><p>{t("Open the Mods, Resource packs or Shader packs tab to add some. Added files by hand or with a modpack? Press Scan folders.")}</p></div>
          ) : (
            <div className="list">

              {installed.map((m) => {
                const up = updates.find((u) => u.project_id === m.project_id);
                return (
                  <div className="card inst" key={m.project_id}>

                    <div className="grow"><strong>{m.title}</strong><div className="meta">{m.project_id.startsWith("local-") ? t("Not on Modrinth") : m.version_number} · {m.kind} · {m.filename}</div></div>
                    {up && <button className="btn primary" disabled={busy.has(m.project_id)}
                      onClick={() => work(m.project_id, async () => { await api.update(instance.id, m.project_id); setUpdates((x) => x.filter((u) => u.project_id !== m.project_id)); return t("{0} updated to {1}.", m.title, up.latest); })}>

                      {t("Update to")}{" "}{up.latest}</button>}
                    {!m.project_id.startsWith("local-") && <button className="btn" disabled={busy.has(m.project_id)} onClick={() => setPick({ type: "change", m })}>{t("Version…")}</button>}
                    <button className="btn danger" disabled={busy.has(m.project_id)}
                      onClick={() => work(m.project_id, async () => {
                        const deps = await api.dependents(instance.id, m.project_id);
                        if (deps.length) { setConfirm({ m, deps }); return; }
                        await api.uninstall(instance.id, m.project_id);
                        return t("{0} removed.", m.title);
                      })}>{t("Remove")}</button>
                  </div>
                );
              })}
            </div>
          )}
        </>
      ) : (
        <Browse
          key={tab}
          hint={t("Search {0} for Minecraft {1}", t(TABS.find((x) => x.id === tab)!.label).toLocaleLowerCase(document.documentElement.lang), instance.mc_version)}
          extraKey={`${instance.id}:${tab}`}
          fetchPage={(q, s, o, l) => api.search(instance.id, tab as Kind, q, s, o, l)}
          onOpen={(h) => setPick({ type: "install", hit: h, kind: tab as Kind, tab: "about" })}
          action={(h) => isInstalled(h.project_id)
            ? <span className="meta">{t("✓ Installed")}</span>
            : <button className="btn primary" disabled={busy.has(h.project_id)} onClick={() => setPick({ type: "install", hit: h, kind: tab as Kind, tab: "download" })}>

                {busy.has(h.project_id) ? t("Installing…") : t("Install")}</button>}
        />
      )}
    </>
  );
}
