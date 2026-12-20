import { useEffect, useMemo, useState } from "react";
import { VersionInfo } from "../api";

const TYPE_LABEL: Record<string, string> = { release: "Release", beta: "Beta", alpha: "Alpha" };

function games(v: VersionInfo): string {
  const g = v.game_versions;
  return g.length <= 4 ? g.join(", ") : `${g.slice(0, 4).join(", ")} +${g.length - 4}`;
}

/** Lists every version of a mod or modpack (releases, betas and alphas) and lets the player pick one. */
export default function ProjectVersionPicker({ title, load, currentId, confirmLabel, onPick, onCancel }: {
  title: string;
  load: () => Promise<VersionInfo[]>;
  currentId?: string;
  confirmLabel: string;
  onPick: (v: VersionInfo) => void;
  onCancel: () => void;
}) {
  const [list, setList] = useState<VersionInfo[] | null>(null);
  const [error, setError] = useState("");
  const [sel, setSel] = useState("");
  const [pre, setPre] = useState(true);

  useEffect(() => {
    let alive = true;
    load().then((v) => {
      if (!alive) return;
      setList(v);
      setSel(v.find((x) => x.id === currentId)?.id ?? v.find((x) => x.version_type === "release")?.id ?? v[0]?.id ?? "");
    }).catch((e) => alive && setError(String(e)));
    return () => { alive = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const latestRelease = useMemo(() => list?.find((v) => v.version_type === "release")?.id, [list]);
  const shown = useMemo(() => (list ?? []).filter((v) => pre || v.version_type === "release" || v.id === currentId), [list, pre, currentId]);
  const chosen = list?.find((v) => v.id === sel);

  return (
    <div className="scrim" onClick={onCancel}>
      <div className="modal wide" role="dialog" aria-modal="true" aria-label={title} onClick={(e) => e.stopPropagation()}>
        <h2>{title}</h2>
        {error && <p className="err">{error}</p>}
        {!list && !error && <p className="meta">Loading versions…</p>}
        {list && list.length === 0 && <p className="meta">No versions are available for this instance.</p>}
        {list && list.length > 0 && (
          <>
            <label className="lab" style={{ flexDirection: "row", alignItems: "center", gap: 8 }}>
              <input type="checkbox" checked={pre} onChange={(e) => setPre(e.target.checked)} /> Show beta and alpha versions</label>
            <div className="vrows" role="listbox" aria-label="Versions">
              {shown.map((v) => (
                <button key={v.id} role="option" aria-selected={sel === v.id} className="vrow" onClick={() => setSel(v.id)} onDoubleClick={() => onPick(v)}>
                  <span className="vtop">
                    <strong>{v.version_number || v.name}</strong>
                    <span className={`vt vt-${v.version_type}`}>{TYPE_LABEL[v.version_type] ?? v.version_type}</span>
                    {v.id === latestRelease && <span className="vt vt-latest">Latest release</span>}
                    {v.id === currentId && <span className="vt vt-now">Installed</span>}
                  </span>
                  <span className="meta">{v.name && v.name !== v.version_number ? `${v.name} · ` : ""}Minecraft {games(v)} · {v.loaders.join(", ") || "any loader"} · {v.date_published ? new Date(v.date_published).toLocaleDateString() : ""}</span>
                </button>
              ))}
            </div>
            {chosen && chosen.version_type !== "release" && <p className="meta">This is a {chosen.version_type} version. It may be unfinished or have bugs.</p>}
          </>
        )}
        <div className="row">
          <button className="btn" onClick={onCancel}>Cancel</button>
          <button className="btn primary" disabled={!chosen || chosen.id === currentId} onClick={() => chosen && onPick(chosen)}>{confirmLabel}</button>
        </div>
      </div>
    </div>
  );
}
