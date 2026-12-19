import { useEffect, useState } from "react";
import { Account, api } from "./api";
import Login from "./components/Login";
import { LauncherProvider, useLauncher } from "./launcher";
import Library from "./pages/Library";
import Discover from "./pages/Discover";
import Downloads from "./pages/Downloads";
import Settings from "./pages/Settings";

type Page = "library" | "discover" | "downloads" | "settings";
const NAV: { id: Page; label: string }[] = [
  { id: "library", label: "Library" }, { id: "discover", label: "Discover" }, { id: "downloads", label: "Downloads" }, { id: "settings", label: "Settings" },
];

function Shell({ account, onLogout }: { account: Account; onLogout: () => void }) {
  const [page, setPage] = useState<Page>("library");
  const [theme, setTheme] = useState<"dark" | "light">(() => (localStorage.getItem("theme") as "dark" | "light") ?? "dark");
  const { status } = useLauncher();
  useEffect(() => { document.documentElement.dataset.theme = theme; localStorage.setItem("theme", theme); }, [theme]);
  const active = Object.values(status).filter((s) => s.state === "installing").length;

  return (
    <div className="shell">
      <nav className="side" aria-label="Main">
        <div className="brand"><span className="logo" />BlockMC</div>
        {NAV.map((n) => (
          <button key={n.id} className="nav" aria-current={page === n.id ? "page" : undefined} onClick={() => setPage(n.id)}>
            {n.label}{n.id === "downloads" && active > 0 && <span className="badge">{active}</span>}
          </button>
        ))}
        <div className="acct">
          <div className="meta">Playing as</div>
          <strong>{account.username}</strong>
          <button className="btn" onClick={() => api.logout().then(onLogout)}>Log out</button>
        </div>
      </nav>
      <main className="main"><div className="content">
        {page === "library" && <Library onDiscover={() => setPage("discover")} />}
        {page === "discover" && <Discover onInstalled={() => setPage("library")} />}
        {page === "downloads" && <Downloads />}
        {page === "settings" && <Settings theme={theme} setTheme={setTheme} />}
      </div></main>
    </div>
  );
}

export default function App() {
  const [account, setAccount] = useState<Account | null | undefined>(undefined);
  useEffect(() => {
    document.documentElement.dataset.theme = (localStorage.getItem("theme") as string) ?? "dark";
    api.account().then(setAccount).catch(() => setAccount(null));
  }, []);
  if (account === undefined) return null;
  if (account === null) return <Login onDone={setAccount} />;
  return <LauncherProvider><Shell account={account} onLogout={() => setAccount(null)} /></LauncherProvider>;
}
