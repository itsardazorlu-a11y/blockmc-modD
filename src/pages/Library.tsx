import { t } from "../i18n";
import { useEffect, useMemo, useState } from "react";
import { api, Instance, InstallStatus, loaderLabel } from "../api";
import CreateInstance from "../components/CreateInstance";
import { ConfirmDialog, RenameDialog } from "../components/Dialogs";
import InstallBar from "../components/InstallBar";
import { JavaNotice } from "../components/JavaPanel";
import PlayButton from "../components/PlayButton";
import { useLauncher } from "../launcher";
import InstancePage from "./InstancePage";

function statusTag(st: InstallStatus | undefined) {
  if (!st) return <span className="tag tag-new">{t("Ready to install")}</span>;
  if (st.state === "ready") return <span className="tag tag-ok">{t("Ready")}</span>;
  if (st.state === "installing") return <span className="tag tag-warn">{t("Installing…")}</span>;
  return <span className="tag tag-warn">{t("Failed")}</span>;
}

export default function Library({ onDiscover }: { onDiscover: () => void }) {
  const [items, setItems] = useState<Instance[]>([]);
  const [q, setQ] = useState("");
  const [view, setView] = useState<"grid" | "list">("grid");
  const [creating, setCreating] = useState(false);
  const [open, setOpen] = useState<Instance | null>(null);
  const [error, setError] = useState("");
  const [deleting, setDeleting] = useState<Instance | null>(null);
  const [renaming, setRenaming] = useState<Instance | null>(null);
  const { status, refresh } = useLauncher();

  const load = () => api.list().then(setItems).catch((e) => setError(String(e)));
  useEffect(() => { load(); }, []);
  const shown = useMemo(() => items.filter((i) => i.name.toLowerCase().includes(q.toLowerCase())), [items, q]);

  async function remove(i: Instance) {
    setDeleting(null);
    try { await api.remove(i.id); await load(); } catch (e) { setError(String(e)); }
  }
  async function duplicate(i: Instance) {
    setError("");
    try { await api.duplicate(i.id); await load(); } catch (e) { setError(String(e)); }
  }

  if (open) return <InstancePage instance={open} onBack={() => setOpen(null)} />;

  return (
    <>

      <div className="head">
        <div>
          <h1>Library</h1>
          <p className="sub">{t("Your instances. Each one is an isolated set of mods, resource packs and shaders for one Minecraft version.")}</p>
        </div>
        <input className="field" style={{ width: 260 }} placeholder={t("Search instances")} value={q} onChange={(e) => setQ(e.target.value)} />
        <div className="seg" role="group" aria-label={t("View")}>

          <button aria-pressed={view === "grid"} onClick={() => setView("grid")}>{t("Grid")}</button>
          <button aria-pressed={view === "list"} onClick={() => setView("list")}>{t("List")}</button>
        </div>
        <button className="btn primary" onClick={() => setCreating(true)}>{t("New instance")}</button>
      </div>
      <JavaNotice />
      {error && <p className="err">{error}</p>}
      {items.length === 0 ? (
        <div className="empty">

          <h2>{t("No instances yet")}</h2>
          <p>{t("Create your first instance to get started, or browse modpacks to install one straight into your Library.")}</p>
          <div className="row" style={{ justifyContent: "center", gap: 12 }}>

            <button className="btn primary" onClick={() => setCreating(true)}>{t("Create an instance")}</button>
            <button className="btn" onClick={onDiscover}>{t("Browse modpacks")}</button>
          </div>
        </div>
      ) : (
        <div className={view === "grid" ? "grid" : "list"}>

          {shown.map((i) => (
            <div className="card inst" key={i.id}>

              <div className="icon">{i.name.charAt(0).toUpperCase()}</div>
              <div className="grow"><strong>{i.name}</strong><div className="tags"><span className="tag">{i.mc_version}</span><span className="tag">{loaderLabel(i.loader)}</span>{statusTag(status[i.id])}</div><InstallBar id={i.id} /></div>
              <div className="row">

                <PlayButton id={i.id} onError={setError} />
                <button className="btn" onClick={() => setOpen(i)}>{t("Open")}</button>
                <button className="btn" onClick={() => setRenaming(i)}>{t("Rename")}</button>
                <button className="btn" onClick={() => duplicate(i)}>{t("Duplicate")}</button>
                <button className="btn danger" onClick={() => setDeleting(i)}>{t("Delete")}</button>
              </div>
            </div>
          ))}
          {shown.length === 0 && <div className="meta">{t("No instances match \"")}{q}".</div>}
        </div>
      )}
      {deleting && <ConfirmDialog title={t("Delete \"{0}\"?", deleting.name)} message={t("This permanently deletes the instance with all of its mods, worlds and settings. This cannot be undone.")} confirmLabel={t("Delete instance")} danger
        onConfirm={() => remove(deleting)} onCancel={() => setDeleting(null)} />}
      {renaming && <RenameDialog initial={renaming.name} onCancel={() => setRenaming(null)}
        onSave={async (n) => { await api.rename(renaming.id, n); setRenaming(null); await load(); }} />}
      {creating && <CreateInstance onClose={() => setCreating(false)} onCreated={() => { setCreating(false); load(); refresh(); }} />}
    </>
  );
}
