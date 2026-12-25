import { useState } from "react";
import { useBrowser, useUi } from "../context";
import { isContact, joinAddress, NAME, shareLink } from "../lib/address";
import { api, type Opened } from "../lib/api";
import { formatDate } from "../lib/format";
import { useLoad } from "../lib/useLoad";
import { AppPanel } from "./AppPanel";
import { Icon } from "./Icon";
import { Field, IconButton, Key, Switch } from "./controls";
import { Seal } from "./Seal";

interface Props {
  opened: Opened;
  path: string;
  onClose: () => void;
}

/** Side panel of an open site: what is known about it and what can be done with it. */
export function SitePanel({ opened, path, onClose }: Props) {
  const { t } = useUi();
  const [section, setSection] = useState<"info" | "app">(opened.isApp ? "app" : "info");
  const sections = ["info", "app"] as const;

  return (
    <aside className="panel" aria-label={t.toolbar.panel}>
      <div className="panel-head">
        {opened.isApp ? (
          <div className="segments">
            {sections.map((id) => (
              <button key={id} type="button" aria-pressed={section === id} onClick={() => setSection(id)}>
                {t.site[id]}
              </button>
            ))}
          </div>
        ) : (
          <h2>{t.site.info}</h2>
        )}
        <IconButton icon="close" label={t.common.close} onClick={onClose} />
      </div>
      <div className="panel-body">
        {section === "app" && opened.isApp ? (
          <AppPanel address={opened.site.address} />
        ) : (
          <SiteInfoSection opened={opened} path={path} />
        )}
      </div>
    </aside>
  );
}

function SiteInfoSection({ opened, path }: { opened: Opened; path: string }) {
  const { t, lang, toast, fail } = useUi();
  const { store, visit, scripts, setScripts } = useBrowser();
  const { site } = opened;
  const names = useLoad(api.getNames, site.address);
  const [name, setName] = useState(opened.name ?? "");
  const [busy, setBusy] = useState(false);
  const trusted = names.data?.trusted.some((p) => p.address === site.address) ?? false;
  const nameProblem = name && !NAME.test(name) ? t.names.invalidName : null;

  const run = async (action: () => Promise<void>) => {
    setBusy(true);
    try {
      await action();
    } catch (error) {
      fail(error);
    } finally {
      setBusy(false);
    }
  };

  const setKept = (pinned: boolean) =>
    run(async () => {
      await (pinned ? api.pinSite(site.address) : api.unpinSite(site.address));
      store.updateSite(site.address, { pinned });
      toast(pinned ? t.site.kept : t.site.unkept);
    });

  const saveName = (event: React.FormEvent) => {
    event.preventDefault();
    void run(async () => {
      await api.setName(name, site.address);
      store.updateSite(site.address, { name });
      toast(t.site.nameSaved(name));
    });
  };

  const external = (url: string) => api.openExternal(url).catch(fail);

  return (
    <>
      <header className="site-head">
        <Seal address={site.address} size={44} />
        <div>
          <h3>{site.title || t.common.noTitle}</h3>
          <Key address={site.address} seal={false} />
        </div>
      </header>
      {site.description && <p className="site-description">{site.description}</p>}

      {opened.own ? (
        <button type="button" className="button wide" onClick={() => visit({ kind: "view", view: "publish" })}>
          <Icon name="publish" />
          {t.start.ownUpdate}
        </button>
      ) : opened.pinned ? (
        <div className="keep" data-on>
          <Icon name="check" />
          <span>{t.site.keeping}</span>
          <button type="button" className="button quiet" disabled={busy} onClick={() => setKept(false)}>
            {t.site.unkeep}
          </button>
        </div>
      ) : (
        <div className="keep">
          <button type="button" className="button primary wide" disabled={busy} onClick={() => setKept(true)}>
            <Icon name="library" />
            {t.site.keep}
          </button>
          <p className="hint">{t.site.keepBody}</p>
        </div>
      )}

      <div className="actions">
        {site.contact && isContact(site.contact) && (
          <button type="button" onClick={() => external(site.contact as string)}>
            <Icon name="message" />
            {t.site.message}
          </button>
        )}
        <button type="button" onClick={() => external(shareLink(site.title, joinAddress(site.address, path)))}>
          <Icon name="share" />
          {t.site.share}
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={() =>
            run(async () => {
              const saved = await api.downloadSite(site.address);
              if (saved) toast(t.site.downloaded(saved));
            })
          }
        >
          <Icon name="download" />
          {t.site.download}
        </button>
      </div>

      <dl className="facts">
        {site.tags.length > 0 && (
          <div>
            <dt>{t.site.tags}</dt>
            <dd className="tags">
              {site.tags.map((tag) => (
                <button
                  key={tag}
                  type="button"
                  className="tag"
                  onClick={() => visit({ kind: "view", view: "discover", arg: tag })}
                >
                  {tag}
                </button>
              ))}
            </dd>
          </div>
        )}
        <div>
          <dt>{t.site.version}</dt>
          <dd>{site.version}</dd>
        </div>
        <div>
          <dt>{t.site.published}</dt>
          <dd>{formatDate(site.publishedAt, lang)}</dd>
        </div>
      </dl>
      <p className="assurance">
        <Icon name="signed" size={16} />
        {t.site.signedBy}
      </p>
      {site.encrypted && (
        <p className="assurance">
          <Icon name="unlock" size={16} />
          {t.site.encryptedYes}
        </p>
      )}

      {!opened.own && (
        <>
          <form className="inline-form" onSubmit={saveName}>
            <Field
              label={t.site.nameLabel}
              placeholder={t.site.namePlaceholder}
              value={name}
              spellCheck={false}
              autoComplete="off"
              problem={nameProblem}
              onChange={(event) => setName(event.target.value.toLowerCase())}
            />
            <button
              type="submit"
              className="button"
              disabled={busy || !name || nameProblem !== null || name === opened.name}
            >
              {t.common.save}
            </button>
          </form>
          <Switch
            label={t.site.trust}
            hint={t.site.trustBody}
            checked={trusted}
            disabled={!names.data || busy}
            onChange={(on) =>
              run(async () => {
                await api.setTrusted(site.address, on);
                await names.reload();
              })
            }
          />
        </>
      )}
      <Switch
        label={t.site.scripts}
        hint={t.site.scriptsBody}
        checked={scripts}
        onChange={(on) => void setScripts(on)}
      />
    </>
  );
}
