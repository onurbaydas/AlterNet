import { useState } from "react";
import { useBrowser, useUi } from "../context";
import { Icon } from "../components/Icon";
import { Key, Problem, Skeleton } from "../components/controls";
import { Seal } from "../components/Seal";
import { api } from "../lib/api";
import { decodePath, joinAddress } from "../lib/address";
import { useBookmarks } from "../lib/bookmarks";
import { formatDate } from "../lib/format";
import { useLoad, useRefreshOnShow } from "../lib/useLoad";

const SHOWN_SITES = 8;

export function Start() {
  const { t, lang } = useUi();
  const { visit, openSite } = useBrowser();
  const bookmarks = useBookmarks();
  const own = useLoad(api.ownSite);
  const pins = useLoad(api.listPins);
  useRefreshOnShow(own, pins);
  const [tag, setTag] = useState("");
  const kept = pins.data?.filter((p) => !p.own) ?? [];

  return (
    <div className="view start">
      <form
        className="start-search"
        role="search"
        onSubmit={(event) => {
          event.preventDefault();
          if (tag.trim()) visit({ kind: "view", view: "discover", arg: tag.trim() });
        }}
      >
        <Icon name="discover" size={20} />
        <input
          value={tag}
          aria-label={t.start.searchLabel}
          placeholder={t.start.searchPlaceholder}
          onChange={(event) => setTag(event.target.value)}
        />
        <button type="submit" className="button primary">
          {t.start.search}
        </button>
      </form>

      <section aria-labelledby="start-own">
        <h2 id="start-own">{t.start.ownTitle}</h2>
        {own.error ? (
          <Problem error={own.error} onRetry={own.reload} />
        ) : own.loading && !own.data ? (
          <Skeleton rows={1} />
        ) : own.data ? (
          <div className="own-site">
            <Seal address={own.data.address} size={48} />
            <div>
              <button type="button" className="site-link large" onClick={() => openSite(own.data?.uri ?? "")}>
                {own.data.title || t.common.noTitle}
              </button>
              <p className="meta">
                <Key address={own.data.address} seal={false} />
                <span>{formatDate(own.data.publishedAt, lang)}</span>
              </p>
            </div>
            <button type="button" className="button" onClick={() => visit({ kind: "view", view: "publish" })}>
              <Icon name="publish" />
              {t.start.ownUpdate}
            </button>
          </div>
        ) : (
          <div className="empty">
            <p>{t.start.ownEmpty}</p>
            <button type="button" className="button" onClick={() => visit({ kind: "view", view: "publish" })}>
              {t.start.ownAction}
            </button>
          </div>
        )}
      </section>

      <section aria-labelledby="start-bookmarks">
        <h2 id="start-bookmarks">{t.start.bookmarks}</h2>
        {bookmarks.length === 0 ? (
          <p className="empty">{t.start.bookmarksEmpty}</p>
        ) : (
          <ul className="tiles">
            {bookmarks.map((b) => (
              <li key={b.address + b.path}>
                <button type="button" className="tile" onClick={() => openSite(joinAddress(b.address, b.path))}>
                  <Seal address={b.address} size={32} />
                  <span className="tile-title">{b.title}</span>
                  <span className="tile-path">{b.path === "/" ? "" : decodePath(b.path)}</span>
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>

      <section aria-labelledby="start-kept">
        <div className="section-head">
          <h2 id="start-kept">{t.start.kept}</h2>
          {kept.length > 0 && (
            <button type="button" className="text-button" onClick={() => visit({ kind: "view", view: "library" })}>
              {t.start.all}
            </button>
          )}
        </div>
        {pins.error ? (
          <Problem error={pins.error} onRetry={pins.reload} />
        ) : pins.loading && !pins.data ? (
          <Skeleton />
        ) : kept.length === 0 ? (
          <p className="empty">{t.start.keptEmpty}</p>
        ) : (
          <ul className="kept">
            {kept.slice(0, SHOWN_SITES).map(({ site }) => (
              <li key={site.address}>
                <button type="button" onClick={() => openSite(site.uri)}>
                  <Seal address={site.address} size={28} />
                  <span>
                    <strong>{site.title || t.common.noTitle}</strong>
                    <span>{site.description}</span>
                  </span>
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}
