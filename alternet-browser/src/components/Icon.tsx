const paths = {
  back: "M12 4.5 6.5 10l5.5 5.5",
  forward: "M8 4.5 13.5 10 8 15.5",
  reload: "M15.8 10A5.8 5.8 0 1 1 14 5.8L16 7.6M16 4v3.6h-3.6",
  close: "m5.5 5.5 9 9m0-9-9 9",
  home: "M3.5 9.2 10 3.8l6.5 5.4M5.2 8v8h9.6V8",
  star: "m10 3.4 2 4.2 4.6.6-3.4 3.2.9 4.6L10 13.7 5.9 16l.9-4.6-3.4-3.2 4.6-.6z",
  panel: "M3.5 4.5h13v11h-13zM12 4.5v11",
  plus: "M10 4.5v11M4.5 10h11",
  discover: "M9 14.5a5.5 5.5 0 1 0 0-11 5.5 5.5 0 0 0 0 11m4-1.5 3.8 3.8",
  boards: "M3.5 4h9.5v6.5H7.5L5 13v-2.5H3.5zM15 7.5h1.5V14H15v2.5L12.5 14H9",
  publish: "M10 12.5V4M6.5 7.2 10 3.8l3.5 3.4M4 12v4h12v-4",
  names: "M3.8 3.8h6l6.4 6.4-6 6-6.4-6.4zM7 7h.01",
  library: "M4 4h3v12H4zM7 4h3v12H7zM11.4 5l2.7-.8 3 11.2-2.7.8z",
  network: "M10 7.2a1.9 1.9 0 1 0 0-3.8 1.9 1.9 0 0 0 0 3.8M4.9 16.4a1.9 1.9 0 1 0 0-3.8 1.9 1.9 0 0 0 0 3.8m10.2 0a1.9 1.9 0 1 0 0-3.8 1.9 1.9 0 0 0 0 3.8M9 7l-3.1 5.8M11 7l3.1 5.8M6.8 14.5h6.4",
  settings: "M3.5 6.5h7m4 0h2M3.5 13.5h2m4 0h7M12.5 8.3a1.8 1.8 0 1 0 0-3.6 1.8 1.8 0 0 0 0 3.6m-5 7a1.8 1.8 0 1 0 0-3.6 1.8 1.8 0 0 0 0 3.6",
  lock: "M5 9h10v7H5zM7 9V6.8a3 3 0 0 1 6 0V9",
  unlock: "M5 9h10v7H5zM7 9V6.8a3 3 0 0 1 5.8-1",
  signed: "M10 3.2 4.5 5.4v4.2c0 3.4 2.3 5.9 5.5 7.2 3.2-1.3 5.5-3.8 5.5-7.2V5.4zM7.6 10l1.7 1.7 3.2-3.4",
  sun: "M10 13.2a3.2 3.2 0 1 0 0-6.4 3.2 3.2 0 0 0 0 6.4M10 2.5v1.6m0 11.8v1.6M2.5 10h1.6m11.8 0h1.6M4.7 4.7l1.1 1.1m8.4 8.4 1.1 1.1m0-10.6-1.1 1.1m-8.4 8.4-1.1 1.1",
  moon: "M16 11.8A6.5 6.5 0 0 1 8.2 4 6.5 6.5 0 1 0 16 11.8",
  copy: "M7.5 7.5h8.5V16H7.5zM12.5 7.5V4H4v8.5h3.5",
  check: "m4.5 10.5 3.6 3.6 7.4-8",
  folder: "M3.5 5h4.6l1.6 2h6.8v8.5h-13z",
  file: "M5.5 3.5h6l3 3v10h-9zM11.5 3.5v3h3",
  download: "M10 4v8.5M6.5 9.3 10 12.7l3.5-3.4M4 16h12",
  message: "M3.5 4.5h13v9H9l-3.5 3v-3h-2z",
  share: "M14 7a2 2 0 1 0 0-4 2 2 0 0 0 0 4m-8 5a2 2 0 1 0 0-4 2 2 0 0 0 0 4m8 5a2 2 0 1 0 0-4 2 2 0 0 0 0 4M7.8 9l4.4-2.8M7.8 11l4.4 2.8",
  app: "m10 3.2 6 3.3v7L10 16.8l-6-3.3v-7zM4 6.5l6 3.4 6-3.4M10 9.9v6.9",
  alert: "M10 3.8 17 16H3zM10 8.5v3.4M10 13.9v.1",
  trash: "M4 5.5h12M8 5.5V3.8h4v1.7M5.5 5.5l.7 10.7h7.6l.7-10.7M8.5 8.5v5m3-5v5",
  hide: "M3 10s2.5-4.5 7-4.5S17 10 17 10s-2.5 4.5-7 4.5S3 10 3 10M4.5 15.5l11-11",
  privacy: "M10 16.5a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13m0-3a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7m0-3.4v-.2",
  user: "M10 9.6a3 3 0 1 0 0-6 3 3 0 0 0 0 6M4 16.5c.5-3 2.9-4.5 6-4.5s5.500 1.500 6 4.5",
} as const;

export type IconName = keyof typeof paths;

export function Icon({ name, size = 18, filled }: { name: IconName; size?: number; filled?: boolean }) {
  return (
    <svg
      className="icon"
      width={size}
      height={size}
      viewBox="0 0 20 20"
      fill={filled ? "currentColor" : "none"}
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d={paths[name]} />
    </svg>
  );
}
