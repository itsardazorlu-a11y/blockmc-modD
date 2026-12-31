import { t } from "../i18n";
import { useState } from "react";
import { Account, api } from "../api";

type Mode = "offline" | "ely";

export default function Login({ onDone, onCancel }: { onDone: (a: Account) => void; onCancel?: () => void }) {
  const [mode, setMode] = useState<Mode>("offline");
  const [name, setName] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  async function submit() {
    setBusy(true); setError("");
    try {
      if (mode === "ely") { onDone(await api.elyLogin(name, password)); }
      else { onDone(await api.login(name)); }
    } catch (e) { setError(String(e)); setBusy(false); }
  }
  return (
    <div className="login">

      <form className="modal" aria-label={t("Log in")} onSubmit={(e) => { e.preventDefault(); if (name.trim() && !busy) submit(); }}>

        <div className="brand" style={{ padding: 0 }}><span className="logo" />BlockMC</div>
        <h2>{onCancel ? t("Add an account") : t("Welcome")}</h2>
        <div className="seg" role="group" aria-label={t("Account type")} style={{ margin: "0 0 var(--s-3) 0" }}>
          <button aria-pressed={mode === "offline"} onClick={() => { setMode("offline"); setError(""); }}>{t("Offline account")}</button>
          <button aria-pressed={mode === "ely"} onClick={() => { setMode("ely"); setError(""); }}>{t("Ely.by account")}</button>
        </div>
        <label className="lab">{t("Player name")}
          <input className="field" autoFocus maxLength={16} placeholder="Steve" value={name} onChange={(e) => setName(e.target.value)} /></label>
        {mode === "ely" && (
          <label className="lab">{t("Password")}
            <input className="field" type="password" maxLength={128} placeholder={t("Ely.by password")} value={password} onChange={(e) => setPassword(e.target.value)} /></label>
        )}
        <p className="meta">{mode === "ely" ? t("Signs in to Ely.by so your skin, cape and username carry into multiplayer.") : t("This is an offline account, so there is no password.")}</p>
        {error && <div className="err">{error}</div>}
        <div className="row">{onCancel && <button type="button" className="btn" onClick={onCancel}>{t("Cancel")}</button>}<button type="submit" className="btn primary" disabled={busy || !name.trim() || (mode === "ely" && !password.trim())}>{busy ? t("Signing in…") : t("Log in")}</button></div>
      </form>
    </div>
  );
}
