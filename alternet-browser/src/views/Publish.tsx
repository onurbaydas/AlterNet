import { useEffect, useId, useState } from "react";
import { useBrowser, useUi } from "../context";
import { Field, Key, Problem, SecretField, Switch } from "../components/controls";
import { Icon } from "../components/Icon";
import { api, toApiError, type ApiError, type Published } from "../lib/api";
import { isContact, parseTags } from "../lib/address";
import { formatBytes } from "../lib/format";

const MAX_TAGS = 10;

const EMPTY = { path: "", title: "", description: "", tags: "", contact: "", encrypt: false, passphrase: "" };

/** Survives a visit to another view while AlterNet is open. */
let draft: typeof EMPTY | null = null;

export function Publish() {
  const { t, fail } = useUi();
  const { state } = useBrowser();
  const [form, setForm] = useState(draft ?? EMPTY);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<ApiError | null>(null);
  const [done, setDone] = useState<Published | null>(null);
  const descriptionId = useId();

  const change = (part: Partial<typeof EMPTY>) =>
    setForm((old) => {
      draft = { ...old, ...part };
      return draft;
    });

  // A new version usually keeps the details of the last one.
  useEffect(() => {
    if (draft) return;
    let live = true;
    api
      .ownSite()
      .then((site) => {
        if (!live || !site || draft) return;
        setForm({
          ...EMPTY,
          title: site.title,
          description: site.description,
          tags: site.tags.join(", "),
          contact: site.contact ?? "",
          encrypt: site.encrypted,
        });
      })
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, []);

  const { tags, invalid } = parseTags(form.tags);
  const tagsProblem = invalid.length
    ? t.publish.tagsInvalid(invalid.join(", "))
    : tags.length > MAX_TAGS
      ? t.publish.tagsTooMany
      : null;
  const contact = form.contact.trim();
  const contactProblem = contact && !isContact(contact) ? t.publish.contactInvalid : null;
  const ready =
    form.path && !tagsProblem && !contactProblem && (!form.encrypt || form.passphrase);

  const pick = async (directory: boolean) => {
    try {
      const path = await api.pickPath(directory);
      if (path) change({ path });
    } catch (e) {
      fail(e);
    }
  };

  const submit = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!ready) return;
    setBusy(true);
    setError(null);
    try {
      const published = await api.publishSite({
        path: form.path,
        title: form.title.trim(),
        description: form.description.trim(),
        tags,
        contact: contact || null,
        passphrase: form.encrypt ? form.passphrase : null,
      });
      draft = null;
      setDone(published);
    } catch (e) {
      setError(toApiError(e));
    } finally {
      setBusy(false);
    }
  };

  if (done) return <Done published={done} onAgain={() => setDone(null)} />;

  return (
    <div className="view">
      <h1>{t.views.publish}</h1>
      <p className="intro">{t.publish.intro}</p>
      <form className="publish" onSubmit={submit}>
        <div className="publish-fields stack">
          <div className="field">
            <span className="field-label">{t.publish.content}</span>
            <div className="picker">
              <span className={form.path ? "picked" : "picked none"} title={form.path || undefined}>
                <Icon name={form.path ? "folder" : "file"} />
                <bdi>{form.path || t.publish.nothingChosen}</bdi>
              </span>
              <button type="button" className="button" onClick={() => void pick(true)}>
                {t.publish.chooseFolder}
              </button>
              <button type="button" className="button" onClick={() => void pick(false)}>
                {t.publish.chooseFile}
              </button>
            </div>
            <p className="hint">{t.publish.contentHint}</p>
          </div>
          <Field
            label={t.publish.title}
            value={form.title}
            note={t.publish.optional}
            hint={t.publish.titleHint}
            maxLength={100}
            onChange={(event) => change({ title: event.target.value })}
          />
          <div className="field">
            <label htmlFor={descriptionId}>
              {t.publish.description} <span className="note">({t.publish.optional})</span>
            </label>
            <textarea
              id={descriptionId}
              rows={3}
              maxLength={1000}
              value={form.description}
              onChange={(event) => change({ description: event.target.value })}
            />
          </div>
          <Field
            label={t.publish.tags}
            note={t.publish.optional}
            value={form.tags}
            hint={t.publish.tagsHint}
            problem={tagsProblem}
            onChange={(event) => change({ tags: event.target.value })}
          />
          <Field
            label={t.publish.contact}
            note={t.publish.optional}
            value={form.contact}
            placeholder="alterchat://connect?…"
            spellCheck={false}
            hint={t.publish.contactHint}
            problem={contactProblem}
            onChange={(event) => change({ contact: event.target.value })}
          />
          <Switch
            label={t.publish.encrypt}
            hint={t.publish.encryptNote}
            checked={form.encrypt}
            onChange={(encrypt) => change({ encrypt })}
          />
          {form.encrypt && (
            <SecretField
              label={t.publish.passphrase}
              value={form.passphrase}
              autoComplete="new-password"
              hint={t.publish.passphraseHint}
              onChange={(event) => change({ passphrase: event.target.value })}
            />
          )}
        </div>
        <div className="publish-side">
          {state.address && (
            <div className="publish-address">
              <span className="field-label">{t.network.ownAddress}</span>
              <Key address={state.address} />
            </div>
          )}
          <div className="notice">
            <Icon name="alert" />
            <div>
              <strong>{t.publish.recallTitle}</strong>
              <p>{t.publish.recallBody}</p>
            </div>
          </div>
          {state.privacy === "onion" && (
            <div className="notice">
              <Icon name="privacy" />
              <p>{t.publish.onionNote}</p>
            </div>
          )}
          {error && <Problem error={error} />}
          <button type="submit" className="button primary wide" disabled={!ready || busy}>
            {busy ? t.publish.submitting : t.publish.submit}
          </button>
        </div>
      </form>
    </div>
  );
}

function Done({ published, onAgain }: { published: Published; onAgain: () => void }) {
  const { t, lang } = useUi();
  const { openSite } = useBrowser();
  const { site, files, bytes, announced } = published;
  return (
    <div className="view" role="status">
      <h1>{t.publish.done}</h1>
      <div className="done">
        <h2>{site.title || t.common.noTitle}</h2>
        <Key address={site.address} />
        <p>
          {t.publish.doneBody(files, formatBytes(bytes, lang))} {announced ? t.publish.announced : t.publish.notAnnounced}
        </p>
        <p className="hint">{t.publish.keepRunning}</p>
        <div className="row">
          <button type="button" className="button primary" autoFocus onClick={() => openSite(site.uri)}>
            {t.publish.openSite}
          </button>
          <button type="button" className="button" onClick={onAgain}>
            {t.publish.again}
          </button>
        </div>
      </div>
    </div>
  );
}
