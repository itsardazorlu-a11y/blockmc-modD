import { t } from "../i18n";
import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "../api";

const MAX = 3000;

export default function GameLog({ id }: { id: string }) {
  const [lines, setLines] = useState<string[]>([]);
  const box = useRef<HTMLPreElement>(null);
  const stick = useRef(true);

  useEffect(() => {
    let alive = true;
    api.gameLogs(id).then((l) => { if (alive) setLines(l); }).catch(() => {});
    const sub = listen<{ instance_id: string; line: string }>("game-line", (e) => {
      if (e.payload.instance_id !== id) return;
      setLines((l) => (l.length >= MAX ? [...l.slice(l.length - MAX + 1), e.payload.line] : [...l, e.payload.line]));
    });
    return () => { alive = false; sub.then((un) => un()); };
  }, [id]);

  useEffect(() => { const b = box.current; if (b && stick.current) b.scrollTop = b.scrollHeight; }, [lines]);

  return (
    <>

      <pre className="logbox" ref={box} tabIndex={0} aria-label={t("Game log")}
        onScroll={(e) => { const b = e.currentTarget; stick.current = b.scrollHeight - b.scrollTop - b.clientHeight < 40; }}>

        {lines.length ? lines.join("\n") : t("Nothing yet. Press Play and the game's output will appear here.")}
      </pre>
      <div className="row" style={{ justifyContent: "flex-start", marginTop: 8 }}>

        <button className="btn" onClick={() => setLines([])}>{t("Clear view")}</button>
        <button className="btn" onClick={() => api.openLogsFolder().catch(() => {})}>{t("Open launcher logs")}</button>
      </div>
    </>
  );
}
