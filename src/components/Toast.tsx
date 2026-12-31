import { createContext, useContext, useCallback, useState, useMemo, ReactNode, useEffect } from "react";
import { t } from "../i18n";

export type ToastKind = "ok" | "err" | "warn";

export interface Toast { id: string; kind: ToastKind; title: string; message?: string; }

const ToastContext = createContext<{
  show: (toast: Omit<Toast, "id">) => void;
  dismiss: (id: string) => void;
  toasts: Toast[];
} | null>(null);

let nextId = 0;

export function ToastProvider({ children }: { children: ReactNode }) {
  const [toasts, setToasts] = useState<Toast[]>([]);

  const show = useCallback((t: Omit<Toast, "id">) => {
    const id = String(++nextId);
    const toast: Toast = { ...t, id };
    setToasts((ts) => [toast, ...ts]);
    setTimeout(() => setToasts((ts) => ts.filter((x) => x.id !== id)), 5000);
  }, []);

  const dismiss = useCallback((id: string) => {
    setToasts((ts) => ts.filter((x) => x.id !== id));
  }, []);

  const value = useMemo(() => ({ show, dismiss, toasts }), [show, dismiss, toasts]);
  return <ToastContext.Provider value={value}>{children}</ToastContext.Provider>;
}

export function useToast() {
  const ctx = useContext(ToastContext);
  if (!ctx) throw new Error("useToast must be used within a ToastProvider");
  return ctx;
}

export default function ToastList() {
  const ctx = useContext(ToastContext);
  if (!ctx) return null;
  const { dismiss, toasts } = ctx;
  useEffect(() => {
    const handle = (e: CustomEvent) => ctx.show(e.detail as any);
    window.addEventListener("blockmc-toast", handle as EventListener);
    return () => window.removeEventListener("blockmc-toast", handle as EventListener);
  }, [ctx.show]);
  return (
    <div className="toasts" aria-label={t("Notifications")} aria-live="polite">
      {toasts.map((toast) => (
        <div key={toast.id} className={`toast ${toast.kind}`} role="alert" aria-label={toast.title}>
          <span className="kind">{toast.kind === "ok" ? t("Success") : toast.kind === "err" ? t("Error") : t("Warning")}</span>
          <span>{toast.title}{toast.message ? ` — ${toast.message}` : ""}</span>
          <button className="close" onClick={() => dismiss(toast.id)} aria-label={t("Dismiss")}>✕</button>
        </div>
      ))}
    </div>
  );
}
