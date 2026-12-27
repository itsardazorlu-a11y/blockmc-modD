import { t } from "../i18n";
import { useEffect, useState } from "react";
import { api, Loader, LOADERS } from "../api";
import VersionPicker from "./VersionPicker";

export default function CreateInstance({ onClose, onCreated }: { onClose: () => void; onCreated: () => void }) {
  const [name, setName] = useState("");
  const [versions, setVersions] = useState<string[] | null>(null);
  const [version, setVersion] = useState("");
  const [loader, setLoader] = useState<Loader>("fabric");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    api.gameVersions()
      .then((v) => { setVersions(v); setVersion(v[0] ?? ""); })
      .catch((e) => { setError(t("Could not load the version list ({0}). Type a version instead.", e)); setVersions([]); });
  }, []);

  async function submit() {
    setBusy(true); setError("");
    try { await api.create(name, version.trim(), loader); onCreated(); } catch (e) { setError(String(e)); setBusy(false); }
  }

  return (
    <div className="scrim" onClick={onClose}>

      <form className="modal" role="dialog" aria-modal="true" aria-label={t("New instance")} onClick={(e) => e.stopPropagation()}
        onSubmit={(e) => { e.preventDefault(); if (name.trim() && version.trim() && !busy) submit(); }}>

        <h2>{t("New instance")}</h2>
        <label className="lab">{t("Name")}
          <input className="field" autoFocus placeholder={t("My survival world")} value={name} onChange={(e) => setName(e.target.value)} /></label>
        <div className="lab">{t("Mod loader")}
          <div className="seg" role="group" aria-label={t("Mod loader")}>

            {LOADERS.map((l) => <button type="button" key={l.id} aria-pressed={loader === l.id} onClick={() => setLoader(l.id)}>{l.label}</button>)}
          </div></div>
        <div className="lab">{t("Minecraft version")}{version && <span className="meta"> {" "}{t("· selected")}{" "}{version}</span>}
          {versions === null ? <div className="meta">{t("Loading versions…")}</div>
            : versions.length > 0 ? <VersionPicker versions={versions} value={version} onChange={setVersion} />
            : <input className="field" placeholder="e.g. 1.21.1" value={version} onChange={(e) => setVersion(e.target.value)} />}
        </div>
        {error && <div className="err">{error}</div>}
        <div className="row">

          <button type="button" className="btn" onClick={onClose}>{t("Cancel")}</button>
          <button type="submit" className="btn primary" disabled={busy || !name.trim() || !version.trim()}>{busy ? t("Creating…") : t("Create instance")}</button>
        </div>
      </form>
    </div>
  );
}
