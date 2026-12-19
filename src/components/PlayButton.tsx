import { useState } from "react";
import { api } from "../api";
import { pct } from "../format";
import { useLauncher } from "../launcher";

/** One button that is Install / Downloading / Play / Stop depending on the instance's state. */
export default function PlayButton({ id, onError }: { id: string; onError: (m: string) => void }) {
  const { status, progress, running, refresh } = useLauncher();
  const [busy, setBusy] = useState(false);
  const st = status[id] ?? { state: "missing" as const };

  async function run(fn: () => Promise<void>) {
    setBusy(true); onError("");
    try { await fn(); } catch (e) { onError(String(e)); }
    setBusy(false); refresh();
  }
  if (running.has(id)) return <button className="btn danger" onClick={() => run(() => api.stopGame(id))}>Stop</button>;
  if (st.state === "ready") return <button className="btn primary" disabled={busy} onClick={() => run(() => api.play(id))}>{busy ? "Starting…" : "Play"}</button>;
  if (st.state === "installing") { const p = progress[id]; return <button className="btn" disabled>{p && p.total_bytes > 0 ? `Downloading ${pct(p.done_bytes, p.total_bytes)}%` : "Preparing…"}</button>; }
  return <button className="btn primary" disabled={busy} onClick={() => run(() => api.installInstance(id))}>{st.state === "failed" ? "Retry download" : "Install game"}</button>;
}
