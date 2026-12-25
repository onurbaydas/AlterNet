import { useBrowser, useUi } from "../context";
import { Problem, Skeleton } from "../components/controls";
import { SiteRow } from "../components/SiteRow";
import { StorageMeter } from "../components/StorageMeter";
import { api, type Pin } from "../lib/api";
import { useLoad, useRefreshOnShow } from "../lib/useLoad";

export function Library() {
  const { t, toast, fail } = useUi();
  const { store, refreshNetwork } = useBrowser();
  const pins = useLoad(api.listPins);
  useRefreshOnShow(pins);

  const setKept = async (pin: Pin, kept: boolean) => {
    const { address } = pin.site;
    try {
      await (kept ? api.pinSite(address) : api.unpinSite(address));
      store.updateSite(address, { pinned: kept });
      if (!kept) toast(t.site.unkept, { label: t.common.undo, run: () => void setKept(pin, true) });
      await Promise.all([pins.reload(), refreshNetwork()]);
    } catch (error) {
      fail(error);
    }
  };

  return (
    <div className="view">
      <h1>{t.views.library}</h1>
      <p className="intro">{t.library.intro}</p>
      <StorageMeter onCleared={pins.reload} />
      <section>
        {pins.error ? (
          <Problem error={pins.error} onRetry={pins.reload} />
        ) : !pins.data ? (
          <Skeleton />
        ) : pins.data.length === 0 ? (
          <p className="empty">{t.library.empty}</p>
        ) : (
          <>
            <h2>{t.library.kept(pins.data.length)}</h2>
            <ul className="site-list">
              {pins.data.map((pin) => (
                <SiteRow key={pin.site.address} site={pin.site} meta={t.library.blocks(pin.blocks)}>
                  {pin.own ? (
                    <span className="badge">{t.site.own}</span>
                  ) : (
                    <button type="button" className="button quiet" onClick={() => void setKept(pin, false)}>
                      {t.site.unkeep}
                    </button>
                  )}
                </SiteRow>
              ))}
            </ul>
          </>
        )}
      </section>
    </div>
  );
}
