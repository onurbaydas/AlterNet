import type { ReactNode } from "react";
import { useBrowser, useUi } from "../context";
import type { SiteInfo } from "../lib/api";
import { shortKey } from "../lib/address";
import { formatDate } from "../lib/format";
import { Icon } from "./Icon";
import { Seal } from "./Seal";

/** One site in a list, with room for actions at the end. */
export function SiteRow({ site, meta, children }: { site: SiteInfo; meta?: string; children?: ReactNode }) {
  const { t, lang } = useUi();
  const { openSite } = useBrowser();
  return (
    <li className="site-row">
      <Seal address={site.address} size={36} />
      <div className="site-row-text">
        <button type="button" className="site-link" onClick={() => openSite(site.uri)}>
          {site.title || t.common.noTitle}
        </button>
        {site.description && <p>{site.description}</p>}
        <p className="meta">
          <code title={site.uri}>{shortKey(site.address)}</code>
          <span>{formatDate(site.publishedAt, lang)}</span>
          {site.encrypted && (
            <span className="with-icon">
              <Icon name="lock" size={13} />
              {t.discover.encrypted}
            </span>
          )}
          {meta && <span>{meta}</span>}
        </p>
      </div>
      {children && <div className="row-actions">{children}</div>}
    </li>
  );
}
