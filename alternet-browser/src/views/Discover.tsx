import { useState } from "react";
import { useBrowser, useUi } from "../context";
import { Problem, Skeleton } from "../components/controls";
import { Icon } from "../components/Icon";
import { SiteRow } from "../components/SiteRow";
import { api } from "../lib/api";
import { parseTags } from "../lib/address";
import { useLoad, useRefreshOnShow } from "../lib/useLoad";

export function Discover({ tag }: { tag: string }) {
  const { t } = useUi();
  const { visit } = useBrowser();
  const [text, setText] = useState(tag);
  const [invalid, setInvalid] = useState(false);
  const pins = useLoad(api.listPins);
  useRefreshOnShow(pins);
  const known = [...new Set(pins.data?.flatMap((p) => p.site.tags) ?? [])].slice(0, 14);

  const search = (event: React.FormEvent) => {
    event.preventDefault();
    const { tags } = parseTags(text.trim().replace(/\s+/g, "-"));
    if (tags[0]) visit({ kind: "view", view: "discover", arg: tags[0] });
    else setInvalid(true);
  };

  return (
    <div className="view">
      <h1>{t.views.discover}</h1>
      <p className="intro">{t.discover.intro}</p>
      <form className="search-form" role="search" onSubmit={search}>
        <Icon name="names" />
        <input
          value={text}
          aria-label={t.discover.label}
          aria-invalid={invalid || undefined}
          placeholder={t.discover.placeholder}
          onChange={(event) => {
            setText(event.target.value);
            setInvalid(false);
          }}
        />
        <button type="submit" className="button primary">
          {t.discover.search}
        </button>
      </form>
      {invalid && (
        <p className="hint problem" role="alert">
          {t.discover.invalid}
        </p>
      )}
      {known.length > 0 && (
        <div className="known-tags">
          <span className="hint">{t.discover.examples}</span>
          {known.map((k) => (
            <button
              key={k}
              type="button"
              className="tag"
              aria-current={k === tag || undefined}
              onClick={() => visit({ kind: "view", view: "discover", arg: k })}
            >
              {k}
            </button>
          ))}
        </div>
      )}
      {tag ? <Results tag={tag} /> : <p className="empty">{t.discover.initial}</p>}
    </div>
  );
}

function Results({ tag }: { tag: string }) {
  const { t } = useUi();
  const sites = useLoad(() => api.searchTag(tag), tag);
  if (sites.error) return <Problem error={sites.error} onRetry={sites.reload} />;
  if (!sites.data) {
    return (
      <section>
        <h2>{t.discover.searching}</h2>
        <Skeleton />
      </section>
    );
  }
  if (sites.data.length === 0) {
    return (
      <div className="empty">
        <p>{t.discover.empty(tag)}</p>
        <p className="hint">{t.discover.emptyHint}</p>
      </div>
    );
  }
  return (
    <section>
      <h2>{t.discover.results(sites.data.length, tag)}</h2>
      <ul className="site-list">
        {sites.data.map((site) => (
          <SiteRow key={site.address} site={site} />
        ))}
      </ul>
    </section>
  );
}
