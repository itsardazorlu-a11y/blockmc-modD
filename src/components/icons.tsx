const base = {
  viewBox: "0 0 24 24",
  fill: "none",
  stroke: "currentColor",
  strokeWidth: 1.8,
  strokeLinecap: "round" as const,
  strokeLinejoin: "round" as const,
  "aria-hidden": true,
};

export function SearchIcon({ size = 18 }: { size?: number }) {
  return <svg {...base} width={size} height={size}><circle cx="11" cy="11" r="7" /><path d="m20 20-3.5-3.5" /></svg>;
}

export function DownloadIcon({ size = 14 }: { size?: number }) {
  return <svg {...base} width={size} height={size}><path d="M12 3v12" /><path d="m7 11 5 5 5-5" /><path d="M4 20h16" /></svg>;
}

export function HeartIcon({ size = 14 }: { size?: number }) {
  return <svg {...base} width={size} height={size}><path d="M20.8 5.6a5 5 0 0 0-7.1 0L12 7.3l-1.7-1.7a5 5 0 0 0-7.1 7.1L12 21l8.8-8.3a5 5 0 0 0 0-7.1Z" /></svg>;
}

export function ClockIcon({ size = 14 }: { size?: number }) {
  return <svg {...base} width={size} height={size}><circle cx="12" cy="12" r="9" /><path d="M12 7v5l3 2" /></svg>;
}

export function ClientIcon({ size = 14 }: { size?: number }) {
  return <svg {...base} width={size} height={size}><rect x="3" y="4" width="18" height="12" rx="2" /><path d="M8 20h8M12 16v4" /></svg>;
}

export function ServerIcon({ size = 14 }: { size?: number }) {
  return <svg {...base} width={size} height={size}><rect x="3" y="4" width="18" height="6" rx="2" /><rect x="3" y="14" width="18" height="6" rx="2" /><path d="M7 7h.01M7 17h.01" /></svg>;
}

export function GlobeIcon({ size = 14 }: { size?: number }) {
  return <svg {...base} width={size} height={size}><circle cx="12" cy="12" r="9" /><path d="M3 12h18M12 3c2.5 2.5 3.5 5.5 3.5 9s-1 6.5-3.5 9c-2.5-2.5-3.5-5.5-3.5-9S9.5 5.5 12 3Z" /></svg>;
}

export function LoaderIcon({ loader, size = 14 }: { loader: string; size?: number }) {
  const props = { ...base, width: size, height: size };
  switch (loader.toLowerCase()) {
    case "fabric":
      return <svg {...props}><path d="M5 6.5 15.5 4l3.5 4.5-10 3L5 6.5Z" /><path d="m5 6.5 4 5v6.5l6.5-4" /></svg>;
    case "forge":
      return <svg {...props}><path d="M12 2.5c1.2 4 5 5.8 5 10.6a5 5 0 0 1-10 0c0-2 .8-3.1 2-4.2.1 2.7 1 3.7 2 3.9-.2-3.6.3-7.1 1-10.3Z" /></svg>;
    case "neoforge":
      return <svg {...props}><path d="m12 2.8 6.5 3.7v7.4L12 17.6l-6.5-3.7V6.5L12 2.8Z" /><path d="m5.5 6.5 6.5 3.8 6.5-3.8M12 10.3v11" /></svg>;
    case "quilt":
      return <svg {...props}><path d="M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z" /></svg>;
    default:
      return <svg {...props}><path d="m12 3 8 4.5v9L12 21l-8-4.5v-9L12 3Z" /><path d="m4 7.5 8 4.5 8-4.5M12 12v9" /></svg>;
  }
}
