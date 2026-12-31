import { t } from "../i18n";
import { ReactNode } from "react";
import { Hit } from "../api";

export const fmt = (n: number) => n >= 1e6 ? `${(n / 1e6).toFixed(1)}M` : n >= 1e3 ? `${(n / 1e3).toFixed(n >= 1e4 ? 0 : 1)}k` : String(n);

export default function HitCard({ hit, action, onOpen }: { hit: Hit; action: ReactNode; onOpen?: () => void }) {
  return (
    <article className={`hit${onOpen ? " clickable" : ""}`} onClick={onOpen}>

      {hit.icon_url ? <img className="icon big" src={hit.icon_url} alt="" loading="lazy" /> : <div className="icon big">{hit.title.charAt(0).toUpperCase()}</div>}
      <div className="grow">

        <div style={{ display: "flex", alignItems: "baseline", gap: 8, flexWrap: "wrap" }}>
          {onOpen ? <button className="titlebtn" onClick={(e) => { e.stopPropagation(); onOpen(); }}>{hit.title}</button> : <strong>{hit.title}</strong>}
          <span className="meta">{t("by")}{" "}{hit.author}</span>
        </div>
        <p className="desc">{hit.description}</p>
        <div className="tags">{hit.categories.slice(0, 5).map((c) => <span className="tag" key={c}>{c}</span>)}</div>
      </div>
      <div className="side-col" onClick={(e) => e.stopPropagation()}>

        <div className="stats"><span title={t("Downloads")}>⬇ {fmt(hit.downloads)}</span><span title={t("Followers")}>♥ {fmt(hit.follows)}</span></div>
        {action}
      </div>
    </article>
  );
}
