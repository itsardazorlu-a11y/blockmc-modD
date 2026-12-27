import { t } from "../i18n";
import { useEffect, useState } from "react";
import { api, InstanceSettings, JavaInstall } from "../api";

const EMPTY: InstanceSettings = { memory_mb: null, java_path: null, jvm_args: "", width: null, height: null, fullscreen: false };
const num = (v: string): number | null => (v.trim() === "" || Number.isNaN(Number(v)) ? null : Math.round(Number(v)));

export default function InstanceSettingsForm({ id }: { id: string }) {
  const [s, setS] = useState<InstanceSettings>(EMPTY);
  const [javas, setJavas] = useState<JavaInstall[]>([]);
  const [need, setNeed] = useState<number | null>(null);
  const [note, setNote] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    api.getSettings(id).then(setS).catch((e) => setError(String(e)));
    api.scanJava().then((r) => setJavas(r.installs)).catch(() => {});
    api.requiredJava(id).then(setNeed).catch(() => {});
  }, [id]);

  const set = (p: Partial<InstanceSettings>) => { setS((x) => ({ ...x, ...p })); setNote(""); };
  async function save() {
    setError(""); setNote("");
    try { setS(await api.saveSettings(id, s)); setNote(t("Settings saved. They apply the next time you press Play.")); } catch (e) { setError(String(e)); }
  }
  const gb = s.memory_mb === null ? "" : String(+(s.memory_mb / 1024).toFixed(2));

  return (
    <form className="panel" style={{ alignItems: "stretch" }} onSubmit={(e) => { e.preventDefault(); save(); }}>

      <label className="lab">{t("Memory (GB). Leave empty for the default of 4 GB.")}
        <input className="field" type="number" min={0.5} step={0.5} placeholder="4" value={gb} onChange={(e) => { const n = num(e.target.value); set({ memory_mb: n === null ? null : Math.round(Number(e.target.value) * 1024) }); }} /></label>
      <label className="lab">Java{need !== null && <span className="meta"> {" "}{t("· this Minecraft version needs Java")}{" "}{need}{" "}{t("or newer")}</span>}
        <select className="field" value={s.java_path ?? ""} onChange={(e) => set({ java_path: e.target.value || null })}>

          <option value="">{t("Default (the default Java, or automatic if none is set)")}</option>
          {javas.map((j) => { const old = need !== null && j.major < need; return <option key={j.path} value={j.path} disabled={old || !j.is_64bit}>Java {j.major} · {j.path}{old ? t(" (too old for this version)") : !j.is_64bit ? " (32-bit)" : ""}</option>; })}
          {s.java_path && !javas.some((j) => j.path === s.java_path) && <option value={s.java_path}>{s.java_path}</option>}
        </select></label>
      <label className="lab">{t("Extra JVM arguments")}
        <input className="field" placeholder="-XX:+UseZGC -Dexample=1" value={s.jvm_args} onChange={(e) => set({ jvm_args: e.target.value })} /></label>
      <div className="lab">{t("Window size. Leave both empty for the game's default.")}
        <div className="row" style={{ justifyContent: "flex-start" }}>

          <input className="field" style={{ maxWidth: 120 }} type="number" placeholder={t("Width")} value={s.width ?? ""} onChange={(e) => set({ width: num(e.target.value) })} />
          <span className="meta">×</span>
          <input className="field" style={{ maxWidth: 120 }} type="number" placeholder={t("Height")} value={s.height ?? ""} onChange={(e) => set({ height: num(e.target.value) })} />
        </div></div>
      <label className="lab" style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>

        <input type="checkbox" checked={s.fullscreen} onChange={(e) => set({ fullscreen: e.target.checked })} />{" "}{t("Start in fullscreen")}</label>
      {error && <p className="err">{error}</p>}
      {note && <p className="ok">{note}</p>}
      <div className="row" style={{ justifyContent: "flex-start" }}>

        <button type="submit" className="btn primary">{t("Save settings")}</button>
        <button type="button" className="btn" onClick={() => { setS(EMPTY); setNote(""); }}>{t("Reset to defaults")}</button>
      </div>
    </form>
  );
}
