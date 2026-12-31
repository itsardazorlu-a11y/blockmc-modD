import { t } from "../i18n";
import { ReactNode, useEffect, useRef, useState } from "react";
import { Fetcher, Hit, SearchPage } from "../api";
import HitCard from "./HitCard";
import Pager from "./Pager";
import { SearchIcon } from "./icons";

const SORTS = [
  { id: "relevance", label: "Relevance" }, { id: "downloads", label: "Download count" },
  { id: "follows", label: "Follow count" }, { id: "newest", label: "Recently published" }, { id: "updated", label: "Recently updated" },
];
const SIZES = [10, 20, 30, 50];

/** Modrinth-style search page: search bar, toolbar, optional filter sidebar, result cards and pages. */
export default function Browse({ fetchPage, action, onOpen, extraKey = "", sidebar, hint }: {
  fetchPage: Fetcher; action: (h: Hit) => ReactNode; onOpen?: (h: Hit) => void; extraKey?: string; sidebar?: ReactNode; hint?: string;
}) {
  const [input, setInput] = useState("");
  const [p, setP] = useState({ q: "", sort: "relevance", size: 20, page: 1 });
  const [data, setData] = useState<SearchPage>({ hits: [], total_hits: 0 });
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const seq = useRef(0);
  const top = useRef<HTMLDivElement>(null);
  const first = useRef(true);

  useEffect(() => { if (first.current) { first.current = false; return; } setP((x) => ({ ...x, page: 1 })); }, [extraKey]);

  useEffect(() => {
    const id = ++seq.current;
    setLoading(true); setError("");
    fetchPage(p.q, p.sort, (p.page - 1) * p.size, p.size)
      .then((d) => { if (id === seq.current) setData(d); })
      .catch((e) => { if (id === seq.current) { setData({ hits: [], total_hits: 0 }); setError(String(e)); } })
      .finally(() => { if (id === seq.current) setLoading(false); });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [p, extraKey]);

  const pages = Math.max(1, Math.ceil(data.total_hits / p.size));
  const go = (page: number) => { setP((x) => ({ ...x, page })); top.current?.scrollIntoView({ behavior: "smooth", block: "start" }); };

  return (
    <div className={sidebar ? "discover-layout" : "browse-single"} ref={top}>
      {sidebar && <aside className="browse-side">{sidebar}</aside>}
      <div className="browse-main">
        <form className="searchbar" onSubmit={(e) => { e.preventDefault(); setP((x) => ({ ...x, q: input.trim(), page: 1 })); }}>
          <SearchIcon size={18} />
          <input
            className="search-input"
            placeholder={hint ?? t("Search…")}
            aria-label={hint ?? t("Search…")}
            value={input}
            onChange={(e) => setInput(e.target.value)}
          />
        </form>

        <div className="result-toolbar">
          <label className="tool-pill">
            <span>{t("Sort by")}</span>
            <select value={p.sort} onChange={(e) => setP((x) => ({ ...x, sort: e.target.value, page: 1 }))} aria-label={t("Sort by")}>
              {SORTS.map((s) => <option key={s.id} value={s.id}>{t(s.label)}</option>)}
            </select>
          </label>
          <label className="tool-pill">
            <span>{t("View")}</span>
            <select value={p.size} onChange={(e) => setP((x) => ({ ...x, size: Number(e.target.value), page: 1 }))} aria-label={t("View")}>
              {SIZES.map((n) => <option key={n} value={n}>{t("{0} items", n)}</option>)}
            </select>
          </label>
          <span className="results-meta">{loading ? t("Searching…") : t("{0} results", new Intl.NumberFormat().format(data.total_hits))}</span>
          <div className="tool-pager"><Pager page={p.page} pages={pages} onChange={go} /></div>
        </div>

        {error && <p className="err">{error}</p>}
        {!loading && !error && data.hits.length === 0 && <div className="empty"><h2>{t("No results")}</h2><p>{t("Try a different search or change the filters.")}</p></div>}
        <div className={`results${loading ? " dim" : ""}`}>{data.hits.map((h) => <HitCard key={h.project_id} hit={h} action={action(h)} onOpen={onOpen ? () => onOpen(h) : undefined} />)}</div>
      </div>
    </div>
  );
}
