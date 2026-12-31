import { t, useLang } from "../i18n";
import { ReactNode } from "react";
import { Hit } from "../api";
import { timeAgo } from "../format";
import { ClientIcon, ClockIcon, GlobeIcon, LoaderIcon, ServerIcon } from "./icons";

export const fmt = (n: number) => n >= 1e6 ? `${(n / 1e6).toFixed(1)}M` : n >= 1e3 ? `${(n / 1e3).toFixed(n >= 1e4 ? 0 : 1)}k` : String(n);

const LOADERS = new Set(["fabric", "forge", "neoforge", "quilt"]);

function EnvironmentTag({ hit }: { hit: Hit }) {
  const client = hit.client_side === "required" || hit.client_side === "optional";
  const server = hit.server_side === "required" || hit.server_side === "optional";
  if (!hit.client_side && !hit.server_side) return null;
  const both = client && server;
  const label = both ? t("Client and server") : client ? t("Client only") : server ? t("Server only") : t("Unknown");
  return (
    <span className={`tag env${both ? " both" : ""}`}>
      {both ? <GlobeIcon size={12} /> : client ? <ClientIcon size={12} /> : <ServerIcon size={12} />}
      {label}
    </span>
  );
}

export default function HitCard({ hit, action, onOpen }: { hit: Hit; action: ReactNode; onOpen?: () => void }) {
  const lang = useLang();
  const when = timeAgo(hit.date_modified, lang);
  const loaderCat = hit.categories.find((c) => LOADERS.has(c.toLowerCase()));
  const otherCats = hit.categories.filter((c) => !LOADERS.has(c.toLowerCase()));
  const shownCats = otherCats.slice(0, 4);
  const extra = Math.max(0, otherCats.length - shownCats.length);

  return (
    <article className={`hit${onOpen ? " clickable" : ""}`} onClick={onOpen}>
      {hit.icon_url ? <img className="icon big" src={hit.icon_url} alt="" loading="lazy" /> : <div className="icon big">{hit.title.charAt(0).toUpperCase()}</div>}
      <div className="grow hit-body">
        <div className="hit-title-row">
          {onOpen ? <button className="titlebtn" onClick={(e) => { e.stopPropagation(); onOpen(); }}>{hit.title}</button> : <strong className="hit-title">{hit.title}</strong>}
          <span className="meta">{t("by")}{" "}{hit.author}</span>
        </div>
        <p className="desc">{hit.description}</p>
        <div className="tags hit-tags">
          <EnvironmentTag hit={hit} />
          {shownCats.map((c) => <span className="tag" key={c}>{c}</span>)}
          {loaderCat && (
            <span className="tag loader" key={loaderCat}>
              <LoaderIcon loader={loaderCat} size={12} />
              {loaderCat}
            </span>
          )}
          {extra > 0 && <span className="tag more">+{extra}</span>}
        </div>
      </div>
      <div className="side-col hit-side" onClick={(e) => e.stopPropagation()}>
        <div className="hit-stats">
          <span title={t("Downloads")}>⬇ {fmt(hit.downloads)}</span>
          <span title={t("Followers")}>♥ {fmt(hit.follows)}</span>
        </div>
        {when && <span className="hit-time"><ClockIcon size={13} /> {when}</span>}
        {action}
      </div>
    </article>
  );
}
