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
export function JavaNotice() {
  const { report, busy, scan } = useJava();
  if (!report || report.installs.length > 0) return null;
  return (
    <div className="banner" role="alert">
      <span><strong>Java is missing.</strong> {report.message}</span>
      <button className="btn" disabled={busy} onClick={scan}>{busy ? "Scanning…" : "Rescan"}</button>
    </div>
  );
}

export function JavaPanel() {
  const { report, busy, scan } = useJava();
  return (
    <section className="panel">
      <h2>Java on this PC</h2>
      {!report ? <p className="meta">Scanning…</p>
        : report.installs.length === 0 ? <p className="err">{report.message}</p>
        : <div className="list" style={{ width: "100%" }}>{report.installs.map((j) => (
            <div className="card" key={j.path}><div className="grow"><strong>Java {j.major}</strong> <span className="meta">{j.version}{j.is_64bit ? "" : " · 32-bit (not usable)"}</span><div className="meta path-s">{j.path}</div></div></div>
          ))}</div>}
      <button className="btn" disabled={busy} onClick={scan}>{busy ? "Scanning…" : "Rescan"}</button>
    </section>
  );
}
