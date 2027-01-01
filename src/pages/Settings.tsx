import { useEffect, useState } from "react";
import { setLang, t, useLang } from "../i18n";
import { invoke } from "@tauri-apps/api/core";
import { JavaPanel } from "../components/JavaPanel";
import { api } from "../api";

export default function Settings({ theme, setTheme }: { theme: "dark" | "light"; setTheme: (t: "dark" | "light") => void }) {
  const lang = useLang();
  const [dir, setDir] = useState("");
  const [error, setError] = useState("");
  const [note, setNote] = useState("");
  useEffect(() => { api.dataFolder().then(setDir).catch((e) => setError(String(e))); }, []);
  return (
    <>

      <div className="head">
        <div>
          <h1>{t("Settings")}</h1>
          <p className="sub">{t("Appearance, language, Java, data folder and logs.")}</p>
        </div>
      </div>
      <section className="panel">

        <h2>{t("Appearance")}</h2>
        <div className="seg" role="group" aria-label={t("Theme")}>

          <button aria-pressed={theme === "dark"} onClick={() => setTheme("dark")}>{t("Dark")}</button>
          <button aria-pressed={theme === "light"} onClick={() => setTheme("light")}>{t("Light")}</button>
        </div>
      </section>
      <section className="panel">

        <h2>{t("Language")}</h2>
        <p className="meta">{t("The launcher interface and in-game language for new instances.")}</p>
        <div className="seg" role="group" aria-label={t("Language")}>

          <button aria-pressed={lang === "en"} onClick={() => setLang("en")}>English</button>
          <button aria-pressed={lang === "tr"} onClick={() => setLang("tr")}>Türkçe</button>
        </div>
      </section>
      <section className="panel">

        <h2>{t("Your data")}</h2>
        <p className="meta">{t("Instances, mods and worlds are stored here:")}</p>
        <code className="path">{dir || "…"}</code>
        <div style={{ marginTop: 12 }}><button className="btn" onClick={() => api.openDataFolder().catch((e) => setError(String(e)))}>{t("Open folder")}</button></div>
        {error && <p className="err">{error}</p>}
      </section>
      <JavaPanel />
      <section className="panel">

        <h2>{t("Logs")}</h2>
        <p className="meta">{t("The launcher keeps a log of installs, logins and game launches. Each instance also saves the game's output.")}</p>
        <button className="btn" onClick={() => api.openLogsFolder().catch((e) => setError(String(e)))}>{t("Open logs folder")}</button>
      </section>
      <section className="panel">

        <h2>{t("About")}</h2>
        <p className="meta">{t("BlockMC · Minecraft launcher and mod manager, with mods from Modrinth. BlockMC is not affiliated with Modrinth, Mojang or Microsoft.")}</p>
        <button className="btn" onClick={() => invoke<string>("check_for_update").then((msg) => setNote(msg))}>
          {t("Check for updates")}
        </button>
      </section>
    </>
  );
}
