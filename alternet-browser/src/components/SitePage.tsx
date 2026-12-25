import { useEffect, useRef, useState } from "react";
import { useBrowser, useUi } from "../context";
import { api, toApiError, type ApiError, type ErrorCode, type SiteInfo } from "../lib/api";
import { START, type Entry, type Tab, type ViewId } from "../lib/tabs";
import { Dialog } from "./Dialog";
import { Icon, type IconName } from "./Icon";
import { Key, SecretField } from "./controls";

const EXTERNAL = /^(https?:\/\/|mailto:|alterchat:\/\/)/i;
/** A page may ask this often to open an external link after the user said no. */
const MAX_REFUSALS = 3;

/** The site itself: untrusted content in a frame with an origin of its own. */
export function SitePage({ tab, active }: { tab: Tab; active: boolean }) {
  const { t } = useUi();
  const { opened, locked, status, error } = tab.load;

  if (status === "loading") {
    return (
      <div className="state" role="status">
        <span className="spinner large" />
        <h1>{t.page.loading}</h1>
        <p>{t.page.loadingBody}</p>
      </div>
    );
  }
  if (locked) return <PassphrasePage key={tab.load.seq} site={locked} tabId={tab.id} />;
  if (!opened) return <ErrorPage error={error} />;
  return <Frame key={tab.load.seq} tab={tab} url={opened.frameUrl} title={opened.site.title} active={active} />;
}

function Frame({ tab, url, title, active }: { tab: Tab; url: string; title: string; active: boolean }) {
  const { t, fail } = useUi();
  const { store, openSite } = useBrowser();
  const frame = useRef<HTMLIFrameElement>(null);
  const refusals = useRef(0);
  const [external, setExternal] = useState<string | null>(null);
  const { id } = tab;
  const { seq } = tab.load;

  // Messages come from the bridge script, but scripts of the site can send them too.
  // They can therefore only change the path, ask to open a site or ask the user.
  useEffect(() => {
    const onMessage = (event: MessageEvent<unknown>) => {
      if (!frame.current || event.source !== frame.current.contentWindow) return;
      const data = event.data as Record<string, unknown> | null;
      if (typeof data !== "object" || data?.alternet !== 1) return;
      if (data.kind === "nav" && typeof data.path === "string") {
        store.pageShown(id, seq, data.path, typeof data.title === "string" ? data.title : "");
      } else if (typeof data.url === "string" && data.url.length <= 8192 && active) {
        if (data.kind === "open" && /^alter:\/\//i.test(data.url)) openSite(data.url);
        if (data.kind === "external" && EXTERNAL.test(data.url) && refusals.current < MAX_REFUSALS) {
          setExternal(data.url);
        }
      }
    };
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  }, [store, openSite, id, seq, active]);

  return (
    <>
      <iframe
        ref={frame}
        className="site-frame"
        title={t.page.frame(title || t.common.noTitle)}
        sandbox="allow-scripts allow-forms"
        referrerPolicy="no-referrer"
        src={url}
      />
      {external && (
        <Dialog
          title={t.page.externalTitle}
          onClose={() => {
            refusals.current += 1;
            setExternal(null);
          }}
        >
          <p>
            {/^http/i.test(external)
              ? t.page.externalWeb
              : /^mailto/i.test(external)
                ? t.page.externalMail
                : t.page.externalChat}
          </p>
          <code className="url">{external}</code>
          <div className="dialog-actions">
            <button
              type="button"
              className="button"
              onClick={() => {
                refusals.current += 1;
                setExternal(null);
              }}
            >
              {t.common.cancel}
            </button>
            <button
              type="button"
              className="button primary"
              onClick={() => {
                api.openExternal(external).catch(fail);
                setExternal(null);
              }}
            >
              {t.page.externalOpen}
            </button>
          </div>
        </Dialog>
      )}
    </>
  );
}

const HELP: Partial<Record<ErrorCode, { view: ViewId; label: "openLibrary" | "openNetwork" | "openSettings" | "addName" }>> = {
  not_found: { view: "network", label: "openNetwork" },
  network: { view: "network", label: "openNetwork" },
  unknown_name: { view: "names", label: "addName" },
  quota: { view: "library", label: "openLibrary" },
  in_use: { view: "settings", label: "openSettings" },
};

/** Shown for every failed load; without an error the user stopped the load. */
function ErrorPage({ error }: { error: ApiError | null }) {
  const { t } = useUi();
  const { store, visit } = useBrowser();
  const help = error && HELP[error.code];
  const icon: IconName = error?.code === "unknown_name" ? "names" : error?.code === "network" ? "network" : "alert";
  const go = (entry: Entry) => () => visit(entry);
  return (
    <div className="state" role={error ? "alert" : undefined}>
      {!error && <h1>{t.page.stopped}</h1>}
      {error && (
        <>
          <Icon name={icon} size={34} />
          <h1>{t.errors[error.code].title}</h1>
          <p>{t.errors[error.code].body}</p>
        </>
      )}
      <div className="row">
        <button type="button" className="button primary" onClick={() => store.reload()}>
          {t.common.retry}
        </button>
        {help && (
          <button type="button" className="button" onClick={go({ kind: "view", view: help.view })}>
            {t.page[help.label]}
          </button>
        )}
        <button type="button" className="button quiet" onClick={go(START)}>
          {t.page.home}
        </button>
      </div>
      {error?.message && (
        <details>
          <summary>{t.common.details}</summary>
          <p className="technical">
            {error.code}: {error.message}
          </p>
        </details>
      )}
    </div>
  );
}

function PassphrasePage({ site, tabId }: { site: SiteInfo; tabId: number }) {
  const { t, fail } = useUi();
  const { store } = useBrowser();
  const [passphrase, setPassphrase] = useState("");
  const [wrong, setWrong] = useState(false);
  const [busy, setBusy] = useState(false);

  const submit = async (event: React.FormEvent) => {
    event.preventDefault();
    setBusy(true);
    try {
      await api.unlockSite(site.address, passphrase);
      store.reload(tabId);
    } catch (error) {
      setBusy(false);
      if (toApiError(error).code === "wrong_passphrase") setWrong(true);
      else fail(error);
    }
  };

  return (
    <form className="state" onSubmit={submit}>
      <Icon name="lock" size={34} />
      <h1>{t.errors.passphrase_required.title}</h1>
      <p>{t.errors.passphrase_required.body}</p>
      <div className="locked-site">
        <strong>{site.title || t.common.noTitle}</strong>
        <Key address={site.address} />
        {site.description && <p>{site.description}</p>}
      </div>
      <SecretField
        label={t.page.passphrase}
        value={passphrase}
        autoFocus
        autoComplete="off"
        problem={wrong ? t.errors.wrong_passphrase.body : null}
        onChange={(event) => {
          setPassphrase(event.target.value);
          setWrong(false);
        }}
      />
      <button type="submit" className="button primary" disabled={!passphrase || busy}>
        {t.page.unlock}
      </button>
    </form>
  );
}
