import { useBrowser, useUi } from "../context";
import { api } from "../lib/api";
import { formatBytes } from "../lib/format";

export function StorageMeter({ onCleared }: { onCleared?: () => void }) {
  const { t, lang, toast, fail } = useUi();
  const { network, refreshNetwork } = useBrowser();
  const used = network?.used ?? 0;
  const quota = network?.quota ?? 0;

  const clear = async () => {
    try {
      toast(t.library.cleared(formatBytes(await api.clearHistory(), lang)));
      await refreshNetwork();
      onCleared?.();
    } catch (error) {
      fail(error);
    }
  };

  return (
    <section className="storage">
      <div className="section-head">
        <h2>{t.library.storage}</h2>
        {network && <span>{t.library.used(formatBytes(used, lang), formatBytes(quota, lang))}</span>}
      </div>
      <meter min={0} max={quota || 1} value={used} aria-label={t.library.storage} />
      <div className="storage-foot">
        <p className="hint">{t.library.storageBody}</p>
        <button type="button" className="button" onClick={clear}>
          {t.library.clear}
        </button>
      </div>
    </section>
  );
}
