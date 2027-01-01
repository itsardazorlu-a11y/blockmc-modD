import { useEffect, useState } from "react";
import { Account, AccountList, api } from "./api";
import { t, useLang } from "./i18n";
import { invoke } from "@tauri-apps/api/core";
import Login from "./components/Login";
import Toast, { ToastProvider } from "./components/Toast";
import { LauncherProvider, useLauncher } from "./launcher";
import Library from "./pages/Library";
import Discover from "./pages/Discover";
import Downloads from "./pages/Downloads";
import Settings from "./pages/Settings";
import FirstRun from "./components/FirstRun";

type Page = "library" | "discover" | "downloads" | "settings";
const NAV: { id: Page; label: string }[] = [
  { id: "library", label: "Library" }, { id: "discover", label: "Discover" }, { id: "downloads", label: "Downloads" }, { id: "settings", label: "Settings" },
];

function Shell({ account, onChange, onLogout }: { account: Account; onChange: (a: Account) => void; onLogout: () => void }) {
  const [page, setPage] = useState<Page>("library");
  const [theme, setTheme] = useState<"dark" | "light">(() => (localStorage.getItem("theme") as "dark" | "light") ?? "dark");
  const { status } = useLauncher();
  const lang = useLang();
  useEffect(() => { document.documentElement.lang = lang; invoke("set_language", { lang }).catch(() => {}); }, [lang]);
  const [list, setList] = useState<AccountList>({ active: account.username, accounts: [account] });
  const [adding, setAdding] = useState(false);
  useEffect(() => { api.accounts().then(setList).catch(() => {}); }, [account]);
  useEffect(() => { document.documentElement.dataset.theme = theme; localStorage.setItem("theme", theme); }, [theme]);
  const active = Object.values(status).filter((s) => s.state === "installing").length;

  return (
    <div className="shell">
      <nav className="side" aria-label="Main">
        <div className="brand"><span className="logo" />BlockMC</div>
        {NAV.map((n) => (
          <button key={n.id} className="nav" aria-current={page === n.id ? "page" : undefined} onClick={() => setPage(n.id)}>
            {t(n.label)}{n.id === "downloads" && active > 0 && <span className="badge">{active}</span>}
          </button>
        ))}
        <div className="acct">
          <div className="meta">{t("Playing as")}</div>
          <select className="field" aria-label={t("Account")} value={account.username} onChange={(e) => api.switchAccount(e.target.value).then(onChange)}>
            {list.accounts.map((a) => <option key={a.username} value={a.username}>{a.username}</option>)}
          </select>
          <button className="btn" onClick={() => setAdding(true)}>{t("Add account")}</button>
          <button className="btn" onClick={async () => { await api.logout(); const l = await api.accounts(); const next = l.accounts.find((a) => a.username === l.active); next ? onChange(next) : onLogout(); }}>{t("Log out")}</button>
        </div>
      </nav>
      <main className="main"><div className="content">
        {page === "library" && <Library onDiscover={() => setPage("discover")} />}
        {page === "discover" && <Discover onInstalled={() => setPage("library")} />}
        {page === "downloads" && <Downloads />}
        {page === "settings" && <Settings theme={theme} setTheme={setTheme} />}
      </div></main>
      {adding && <Login onCancel={() => setAdding(false)} onDone={(a) => { setAdding(false); onChange(a); }} />}
    </div>
  );
}

export default function App() {
  const [account, setAccount] = useState<Account | null | undefined>(undefined);
  const [firstRunShown, setFirstRunShown] = useState(false);

  useEffect(() => {
    document.documentElement.dataset.theme = (localStorage.getItem("theme") as string) ?? "dark";
    api.account().then(setAccount).catch(() => setAccount(null));
    // Check if this is first run: no account and no data folder content
    api.dataFolder().then((folder) => {
      const hasData = folder && folder.length > 0;
      if (!hasData && !account) {
        setFirstRunShown(true);
      }
    }).catch(() => {
      // No data folder yet - first run
      if (!account) {
        setFirstRunShown(true);
      }
    });
  }, []);

  if (firstRunShown) {
    return <FirstRun onComplete={() => setFirstRunShown(false)} />;
  }

  if (account === undefined) return null;
  if (account === null) return <Login onDone={setAccount} />;

  return (
    <LauncherProvider>
      <ToastProvider>
        <Shell account={account} onChange={setAccount} onLogout={() => setAccount(null)} />
        <Toast />
      </ToastProvider>
    </LauncherProvider>
  );
}