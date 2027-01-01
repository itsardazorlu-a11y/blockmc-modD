import { useEffect, useState } from "react";
import { t } from "../i18n";
import { Account, api } from "../api";

export default function FirstRun({ onComplete }: { onComplete: () => void }) {
  const [mode, setMode] = useState<"welcome" | "accountSetup" | "complete">("welcome");
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [loginMode, setLoginMode] = useState<"offline" | "ely">("offline");
  const [password, setPassword] = useState("");

  useEffect(() => {
    // Check if this is first run by seeing if there are any saved accounts
    api.account().then((acc) => {
      if (acc === null) {
        // No account logged in - first run or user logged out
        setMode("welcome");
      } else if (acc === undefined) {
        // Login screen shown - first run flow
        setMode("welcome");
      } else {
        // Already has data - skip to main app
        setMode("complete");
      }
    }).catch(() => setMode("welcome"));
  }, []);

  const handleLogin = async () => {
    setBusy(true); setError("");
    try {
      if (loginMode === "ely") {
        const acc = await api.elyLogin(name, password);
        api.login(acc.username); // Set as active account
      } else {
        api.login(name);
      }
      setMode("complete");
    } catch (e) { setError(String(e)); setBusy(false); }
  };

  if (mode === "complete") {
    onComplete();
    return null;
  }

  // Build the content based on mode
  let content: React.ReactNode;

  if (mode === "welcome") {
    content = (
      <div>
        <h1>{t("Welcome to BlockMC")}</h1>
        <p>{t("Your Minecraft mod manager and launcher.")}</p>
        <div>
          <label className="lab">{t("Player name or email")}</label>
          <input className="field" placeholder="Steve" value={name} onChange={(e) => setName(e.target.value)} />
          {error && <p className="err">{error}</p>}
          <div style={{ marginTop: 12 }}>
            <button type="button" className="btn" onClick={() => setLoginMode("offline")}>{t("Offline account")}</button>
            <button type="button" className="btn primary" onClick={() => setLoginMode("ely")}>Ely.by account</button>
          </div>
        </div>
      </div>
    );
  } else if (mode === "accountSetup") {
    content = (
      <div>
        <h1>{t("Add Your Account")}</h1>
        <p>{t("Sign in to Ely.by to sync your skin, cape and username to multiplayer.")}</p>
        <div style={{ marginTop: 12 }}>
          <div>
            <button type="button" className="btn" aria-pressed={loginMode === "offline"} onClick={() => setLoginMode("offline")}>{t("Offline account")}</button>
            <button type="button" className="btn" aria-pressed={loginMode === "ely"} onClick={() => setLoginMode("ely")}>Ely.by account</button>
          </div>
          <label className="lab">{t("Player name or email")}</label>
          <input className="field" placeholder="Steve" value={name} onChange={(e) => setName(e.target.value)} />
          {loginMode === "ely" && (
            <div style={{ marginTop: 8 }}>
              <label className="lab">{t("Password")}</label>
              <input className="field" type="password" placeholder="••••••••" value={password} onChange={(e) => setPassword(e.target.value)} />
            </div>
          )}
          <p className="meta">{loginMode === "ely" ? t("Signs in to Ely.by so your skin, cape and username carry into multiplayer.") : t("This is an offline account, so there is no password.")}</p>
          {error && <p className="err">{error}</p>}
          <div style={{ marginTop: 12, display: "flex", justifyContent: "flex-end" }}>
            <button type="button" className="btn" onClick={() => setLoginMode("offline")}>Cancel</button>
            <button type="button" className="btn primary" onClick={handleLogin}>{busy ? t("Signing in…") : t("Log in")}</button>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="first-run-overlay" onClick={(e) => e.stopPropagation()}>
      <div className="first-run-card" onClick={(e) => e.stopPropagation()}>{content}</div>
    </div>
  );
}