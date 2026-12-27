import { t } from "../i18n";
import { useCallback, useEffect, useState } from "react";
import { api, JavaReport } from "../api";

export function useJava() {
  const [report, setReport] = useState<JavaReport | null>(null);
  const [busy, setBusy] = useState(false);
  const scan = useCallback(async () => { setBusy(true); try { setReport(await api.scanJava()); } catch { /* shown as empty */ } setBusy(false); }, []);
  useEffect(() => { scan(); }, [scan]);
  return { report, busy, scan };
}

/** Small warning shown on the Library page only when no Java exists on this PC. */
/** Small warning shown on the Library page only when no Java exists on this PC. */
export function JavaNotice() {
  const { report, busy, scan } = useJava();
  if (!report || report.installs.length > 0) return null;
  return (
    <div className="banner" role="alert">

      <span><strong>{t("Java is missing.")}</strong> {report.message}</span>
      <button className="btn" disabled={busy} onClick={scan}>{busy ? t("Scanning…") : t("Rescan")}</button>
    </div>
  );
}

export function JavaPanel() {
  const { report, busy, scan } = useJava();
  const [path, setPath] = useState("");
  const [error, setError] = useState("");
  async function add() {
    setError("");
    try { await api.addJava(path); setPath(""); await scan(); } catch (e) { setError(String(e)); }
  }
  async function setDefault(p: string | null) { try { await api.setDefaultJava(p); await scan(); } catch (e) { setError(String(e)); } }
  async function remove(p: string) { try { await api.removeJava(p); await scan(); } catch (e) { setError(String(e)); } }
  return (
    <section className="panel">

      <h2>{t("Java on this PC")}</h2>
      {!report ? <p className="meta">{t("Scanning…")}</p>
        : report.installs.length === 0 ? <p className="err">{report.message}</p>
        : <div className="list" style={{ width: "100%" }}>{report.installs.map((j) => (
            <div className="card" key={j.path}>

              <div className="grow"><strong>Java {j.major}</strong> <span className="meta">{j.version}{j.is_64bit ? "" : t(" · 32-bit (not usable)")}{report.manual.includes(j.path) ? t(" · added by you") : ""}</span>{report.default === j.path && <span className="tag" style={{ marginLeft: 8 }}>{t("Default")}</span>}<div className="meta path-s">{j.path}</div></div>
              {report.default === j.path
                ? <button className="btn" onClick={() => setDefault(null)}>{t("Use automatic")}</button>
                : j.is_64bit && <button className="btn" onClick={() => setDefault(j.path)}>{t("Make default")}</button>}
              {report.manual.includes(j.path) && <button className="btn" onClick={() => remove(j.path)}>{t("Remove")}</button>}
            </div>
          ))}</div>}
      <p className="meta">{t("The default Java is used by every instance that has no Java of its own. With \"automatic\", BlockMC picks the oldest Java that fits each Minecraft version. You can also choose a Java for one instance in its Settings tab.")}</p>
      <p className="meta">{t("Missing one? BlockMC looks in the usual places. If your Java is somewhere else, paste the path of the java file or of the Java folder.")}</p>
      <div className="row" style={{ justifyContent: "flex-start", width: "100%" }}>

        <input className="field" style={{ flex: 1 }} placeholder="/opt/jdk-25/bin/java" aria-label={t("Path to Java")} value={path} onChange={(e) => setPath(e.target.value)} />
        <button className="btn" disabled={!path.trim()} onClick={add}>{t("Add Java")}</button>
        <button className="btn" disabled={busy} onClick={scan}>{busy ? t("Scanning…") : t("Rescan")}</button>
      </div>
      {error && <p className="err">{error}</p>}
    </section>
  );
}
