import { t } from "../i18n";
import { fmtBytes, fmtEta, fmtSpeed, pct } from "../format";
import { useLauncher } from "../launcher";

/** Progress bar and error text for one instance; renders nothing when there is nothing to say. */
/** Progress bar and error text for one instance; renders nothing when there is nothing to say. */
export default function InstallBar({ id }: { id: string }) {
  const { status, progress } = useLauncher();
  const st = status[id];
  if (st?.state === "failed") return <div className="err" style={{ margin: 0 }}>{t("Download failed:")}{" "}{st.error}</div>;
  if (st?.state !== "installing") return null;
  const p = progress[id];
  const known = !!p && p.total_bytes > 0;
  return (
    <div className="dl">

      <div className={`bar ${known ? "" : "indeterminate"}`} role="progressbar" aria-valuenow={known ? pct(p.done_bytes, p.total_bytes) : undefined}><i style={{ width: known ? `${pct(p.done_bytes, p.total_bytes)}%` : undefined }} /></div>
      <div className="meta">{known ? t("{0} of {1} · {2} · {3}", fmtBytes(p.done_bytes), fmtBytes(p.total_bytes), fmtSpeed(p.speed_bps), fmtEta(p.eta_secs)) : (p?.stage ?? t("Preparing…"))}</div>
    </div>
  );
}
