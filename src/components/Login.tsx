import { t } from "../i18n";
import { useState } from "react";
import { Account, api } from "../api";

export default function Login({ onDone, onCancel }: { onDone: (a: Account) => void; onCancel?: () => void }) {
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  async function submit() {
    setBusy(true); setError("");
    try { onDone(await api.login(name)); } catch (e) { setError(String(e)); setBusy(false); }
  }
  return (
    <div className="login">

      <form className="modal" aria-label={t("Log in")} onSubmit={(e) => { e.preventDefault(); if (name.trim() && !busy) submit(); }}>

        <div className="brand" style={{ padding: 0 }}><span className="logo" />BlockMC</div>
        <h2>{onCancel ? t("Add an account") : t("Welcome")}</h2>
        <p className="meta">{t("Type the player name you want to use in Minecraft. This is an offline account, so there is no password.")}</p>
        <label className="lab">{t("Player name")}
          <input className="field" autoFocus maxLength={16} placeholder="Steve" value={name} onChange={(e) => setName(e.target.value)} /></label>
        {error && <div className="err">{error}</div>}
        <div className="row">{onCancel && <button type="button" className="btn" onClick={onCancel}>{t("Cancel")}</button>}<button type="submit" className="btn primary" disabled={busy || !name.trim()}>{t("Log in")}</button></div>
      </form>
    </div>
  );
}
