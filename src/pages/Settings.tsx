import { useEffect, useState } from "react";
import { setLang, t, useLang } from "../i18n";
import { invoke } from "@tauri-apps/api/core";
import { JavaPanel } from "../components/JavaPanel";
import { api } from "../api";
import { useToast } from "../components/Toast";

const clip = async (text: string) => {
  if (typeof navigator !== "undefined" && navigator.clipboard) {
    await navigator.clipboard.writeText(text);
  }
};

export default function Settings({ theme, setTheme }: { theme: "dark" | "light"; setTheme: (t: "dark" | "light") => void }) {
  const lang = useLang();
  const [dir, setDir] = useState("");
  const [error, setError] = useState("");
  const [note, setNote] = useState("");
  const [checking, setChecking] = useState(false);
  const { show } = useToast();

  useEffect(() => { api.dataFolder().then(setDir).catch((e) => setError(String(e))); }, []);

  const checkUpdate = async () => {
    setChecking(true);
    try {
      const msg = await invoke<string>("check_for_update");
      setNote(msg);
      const ok = msg.toLowerCase().includes("update available");
      show({ kind: ok ? "ok" : "warn", title: t("Check for updates"), message: msg });
    } catch (e) {
      const err = String(e);
      setNote(err);
      show({ kind: "err", title: t("Check for updates"), message: err });
    } finally {
      setChecking(false);
    }
  };

  const copyDir = async () => {
    await clip(dir);
    show({ kind: "ok", title: t("Copied"), message: dir });
  };

  return (
    <>

      <div className="head">
        <div>
          <h1>{t("Settings")}</h1>
          <p className="sub">{t("Appearance, language, Java, data folder and logs.")}</p>
        </div>
        <div className="row start">
          <button className={`btn primary ${checking ? "opacity-50 cursor-not-allowed" : ""}`} onClick={checkUpdate} disabled={checking}>
            {checking ? t("Checking…") : t("Check for updates")}
          </button>
        </div>
      </div>
      <section className="panel panel-interactive">

        <h2>{t("Appearance")}</h2>
        <div className="seg" role="group" aria-label={t("Theme")}>

          <button aria-pressed={theme === "dark"} onClick={() => setTheme("dark")}>{t("Dark")}</button>
          <button aria-pressed={theme === "light"} onClick={() => setTheme("light")}>{t("Light")}</button>
        </div>
      </section>
      <section className="panel panel-interactive">

        <h2>{t("Language")}</h2>
        <p className="meta">{t("The launcher interface and in-game language for new instances.")}</p>
        <div className="seg" role="group" aria-label={t("Language")}>

          <button aria-pressed={lang === "en"} onClick={() => setLang("en")}>English</button>
          <button aria-pressed={lang === "tr"} onClick={() => setLang("tr")}>Türkçe</button>
        </div>
      </section>
      <section className="panel panel-interactive">

        <h2>{t("Your data")}</h2>
        <p className="meta">{t("Instances, mods and worlds are stored here:")}</p>
        <div className="data-row">
          <code className="path" style={{ flex: 1 }}>{dir || "…"}</code>
          <button className="btn icon" title={t("Copy path")} onClick={copyDir}>
            📋
          </button>
          <div style={{ marginTop: 12 }}><button className="btn" onClick={() => api.openDataFolder().catch((e) => setError(String(e)))}>{t("Open folder")}</button></div>
        </div>
        {error && <p className="err">{error}</p>}
      </section>
      <JavaPanel />
      <section className="panel panel-interactive">

        <h2>{t("Logs")}</h2>
        <p className="meta">{t("The launcher keeps a log of installs, logins and game launches. Each instance also saves the game's output.")}</p>
        <button className="btn" onClick={() => api.openLogsFolder().catch((e) => setError(String(e)))}>{t("Open logs folder")}</button>
      </section>
      <section className="panel panel-interactive" style={{ position: "relative" }}>

        <h2>{t("About")}</h2>
        <p className="meta">{t("BlockMC · Minecraft launcher and mod manager, with mods from Modrinth. BlockMC is not affiliated with Modrinth, Mojang or Microsoft.")}</p>
        {note && (
          <div className="update-note">{note}</div>
        )}
        <p className="meta meta-version">
          v1.3.4 • {t("Updates checked live from GitHub releases")}
        </p>
      </section>
    </>
  );
}
