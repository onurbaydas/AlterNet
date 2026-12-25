import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { useEffect, useState } from "react";
import { useUi } from "../context";
import type { AppState } from "../lib/api";

/** Looks once for a signed update. Stays quiet when offline or when no updater is configured. */
export function UpdateChecker({ privacy }: { privacy: AppState["privacy"] }) {
  const { t, toast } = useUi();
  const [update, setUpdate] = useState<Update | null>(null);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<number | null>(null);

  // The updater connects directly, which would reveal the IP address that
  // onion and Tor mode are meant to hide.
  const allowed = privacy === "clear" || privacy === "padded";
  useEffect(() => {
    if (allowed) check().then(setUpdate, () => undefined);
  }, [allowed]);

  if (!update || !allowed) return null;

  const install = async () => {
    setBusy(true);
    let total = 0;
    let done = 0;
    try {
      await update.downloadAndInstall((event) => {
        if (event.event === "Started") total = event.data.contentLength ?? 0;
        if (event.event === "Progress") {
          done += event.data.chunkLength;
          if (total > 0) setProgress(Math.round((done / total) * 100));
        }
      });
      await relaunch();
    } catch (error) {
      toast(`${t.update.failed}: ${String(error)}`);
      setBusy(false);
    }
  };

  return (
    <aside className="update" role="status">
      <strong>{t.update.available(update.version)}</strong>
      <div className="row">
        <button type="button" className="button primary" disabled={busy} onClick={install}>
          {busy ? `${t.update.installing}${progress === null ? "" : ` ${progress}%`}` : t.update.install}
        </button>
        {!busy && (
          <button type="button" className="button quiet" onClick={() => setUpdate(null)}>
            {t.update.later}
          </button>
        )}
      </div>
    </aside>
  );
}
