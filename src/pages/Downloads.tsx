import { t } from "../i18n";
import { useEffect, useState } from "react";
import { api, Instance } from "../api";
import { fmtBytes, fmtEta, fmtSpeed, pct } from "../format";
import { useLauncher } from "../launcher";

export default function Downloads() {
  const { progress, status } = useLauncher();
  const [names, setNames] = useState<Record<string, string>>({});
  const active = Object.values(progress);
  const installing = Object.entries(status).filter(([id, s]) => s.state === "installing" && !progress[id]).map(([id]) => id);
  const key = [...active.map((p) => p.instance_id), ...installing].join(",");

  useEffect(() => { api.list().then((l: Instance[]) => setNames(Object.fromEntries(l.map((i) => [i.id, i.name])))).catch(() => {}); }, [key]);

  const totalSpeed = active.reduce((a, p) => a + p.speed_bps, 0);
  return (
    <>

      <div className="head">
        <div>
          <h1>{t("Downloads")}</h1>
          <p className="sub">{t("Live progress for game and mod downloads across all your instances.")}</p>
        </div>
        {active.length > 0 && <span className="badge">{fmtSpeed(totalSpeed)}</span>}
      </div>
      {active.length === 0 && installing.length === 0 ? (
        <div className="empty">

          <h2>{t("Nothing is downloading")}</h2>
          <p>{t("When you create an instance or install a modpack, Minecraft and its files download here with live progress and speed.")}</p>
        </div>
      ) : (
        <div className="list">

          {installing.map((id) => (
            <div className="card dlcard" key={id}><div className="grow"><strong>{names[id] ?? id}</strong><div className="meta">{t("Preparing…")}</div><div className="bar indeterminate"><i /></div></div></div>
          ))}
          {active.map((p) => {
            const known = p.total_bytes > 0;
            return (
              <div className="card dlcard" key={p.instance_id}>

                <div className="grow">

                  <div style={{ display: "flex", justifyContent: "space-between", gap: 12, alignItems: "baseline" }}>

                    <strong>{names[p.instance_id] ?? p.instance_id}</strong>
                    <span className="meta">{known ? `${pct(p.done_bytes, p.total_bytes)}%` : ""}</span>
                  </div>
                  <div className="meta">{p.stage}{p.file && known ? ` · ${p.file}` : ""}</div>
                  <div className={`bar ${known ? "" : "indeterminate"}`} role="progressbar" aria-valuenow={known ? pct(p.done_bytes, p.total_bytes) : undefined}><i style={{ width: known ? `${pct(p.done_bytes, p.total_bytes)}%` : undefined }} /></div>
                  {known && <div className="meta">{fmtBytes(p.done_bytes)}{" "}{t("of")}{" "}{fmtBytes(p.total_bytes)} · {fmtSpeed(p.speed_bps)} · {fmtEta(p.eta_secs)} · {p.files_done}/{p.files_total}{" "}{t("files")}</div>}
                </div>
              </div>
            );
          })}
        </div>
      )}
    </>
  );
}
