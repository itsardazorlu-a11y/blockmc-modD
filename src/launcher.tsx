import { createContext, ReactNode, useCallback, useContext, useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, InstallProgress, InstallStatus } from "./api";

interface Ctx {
  status: Record<string, InstallStatus>;
  progress: Record<string, InstallProgress>;
  running: Set<string>;
  refresh: () => void;
}
const LauncherCtx = createContext<Ctx>({ status: {}, progress: {}, running: new Set(), refresh: () => {} });
export const useLauncher = () => useContext(LauncherCtx);

/** Listens to the backend's download and game events so every page can show them. */
export function LauncherProvider({ children }: { children: ReactNode }) {
  const [status, setStatus] = useState<Record<string, InstallStatus>>({});
  const [progress, setProgress] = useState<Record<string, InstallProgress>>({});
  const [running, setRunning] = useState<Set<string>>(new Set());

  const refresh = useCallback(() => {
    api.installStates().then(setStatus).catch(() => {});
    api.runningGames().then((r) => setRunning(new Set(r))).catch(() => {});
  }, []);

  useEffect(() => {
    refresh();
    const subs = [
      listen<InstallProgress>("install-progress", (e) => {
        const p = e.payload;
        setProgress((m) => ({ ...m, [p.instance_id]: p }));
        setStatus((m) => (m[p.instance_id]?.state === "installing" ? m : { ...m, [p.instance_id]: { state: "installing" } }));
      }),
      listen<{ instance_id: string }>("install-done", (e) => {
        setProgress((m) => { const n = { ...m }; delete n[e.payload.instance_id]; return n; });
        refresh();
      }),
      listen<string>("game-started", (e) => setRunning((r) => new Set(r).add(e.payload))),
      listen<{ instance_id: string }>("game-exit", (e) => setRunning((r) => { const n = new Set(r); n.delete(e.payload.instance_id); return n; })),
    ];
    return () => { subs.forEach((s) => s.then((un) => un())); };
  }, [refresh]);

  const value = useMemo(() => ({ status, progress, running, refresh }), [status, progress, running, refresh]);
  return <LauncherCtx.Provider value={value}>{children}</LauncherCtx.Provider>;
}
