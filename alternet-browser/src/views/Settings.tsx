import { relaunch } from "@tauri-apps/plugin-process";
import { useId, useState } from "react";
import { useBrowser, useUi } from "../context";
import { Field, Problem, SecretField, Skeleton, Switch } from "../components/controls";
import { Dialog } from "../components/Dialog";
import { Icon } from "../components/Icon";
import { StorageMeter } from "../components/StorageMeter";
import type { Lang } from "../i18n";
import { api, type Privacy, type Settings } from "../lib/api";
import { THEMES } from "../lib/theme";
import { useLoad } from "../lib/useLoad";

const LEVELS: readonly Privacy[] = ["clear", "padded", "onion", "tor"];
const LANGUAGES: readonly { id: Lang; name: string }[] = [
  { id: "en", name: "English" },
  { id: "tr", name: "Türkçe" },
];
const SOURCE = "https://github.com/onurbaydas/AlterNet";
const MIN_PASSWORD = 8;

export function SettingsView() {
  const { t, lang, setLang, theme, setTheme, fail } = useUi();
  const { state } = useBrowser();
  const settings = useLoad(api.getSettings);
  const [mod, alt] = navigator.platform.startsWith("Mac") ? ["⌘", "⌥"] : ["Ctrl", "Alt"];
  const shortcuts: [string, string[]][] = [
    [t.settings.shortcutNewTab, [mod as string, "T"]],
    [t.settings.shortcutCloseTab, [mod as string, "W"]],
    [t.settings.shortcutAddress, [mod as string, "L"]],
    [t.settings.shortcutReload, [mod as string, "R"]],
    [t.settings.shortcutBookmark, [mod as string, "D"]],
    [t.settings.shortcutHistory, [alt as string, "← →"]],
  ];

  return (
    <div className="view settings">
      <h1>{t.views.settings}</h1>

      <section aria-labelledby="settings-look">
        <h2 id="settings-look">{t.settings.appearance}</h2>
        <Choice
          label={t.settings.theme}
          value={theme}
          options={THEMES.map((id) => ({ id, name: t.themes[id] }))}
          onChange={setTheme}
        />
        <Choice label={t.settings.language} value={lang} options={LANGUAGES} onChange={setLang} />
      </section>

      {settings.error ? (
        <Problem error={settings.error} onRetry={settings.reload} />
      ) : settings.data ? (
        <NetworkForm saved={settings.data} onSaved={settings.reload} />
      ) : (
        <Skeleton rows={6} />
      )}

      <IdentitySection encrypted={state.identityEncrypted} />

      <StorageMeter />
      <p className="hint">{t.settings.historyBody}</p>

      <section aria-labelledby="settings-keys">
        <h2 id="settings-keys">{t.settings.shortcuts}</h2>
        <dl className="shortcuts">
          {shortcuts.map(([name, keys]) => (
            <div key={name}>
              <dt>{name}</dt>
              <dd>
                {keys.map((key) => (
                  <kbd key={key}>{key}</kbd>
                ))}
              </dd>
            </div>
          ))}
        </dl>
      </section>

      <section aria-labelledby="settings-about">
        <h2 id="settings-about">{t.settings.about}</h2>
        <p>
          {t.settings.versionLabel(state.version)}{" "}
          <button type="button" className="text-button" onClick={() => api.openExternal(SOURCE).catch(fail)}>
            {t.settings.source}
          </button>
        </p>
      </section>
    </div>
  );
}

function Choice<T extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: T;
  options: readonly { id: T; name: string }[];
  onChange: (value: T) => void;
}) {
  return (
    <div className="choice" role="group" aria-label={label}>
      <span>{label}</span>
      <div className="segments">
        {options.map(({ id, name }) => (
          <button key={id} type="button" aria-pressed={id === value} onClick={() => onChange(id)}>
            {name}
          </button>
        ))}
      </div>
    </div>
  );
}

function NetworkForm({ saved, onSaved }: { saved: Settings; onSaved: () => Promise<void> }) {
  const { t, toast, fail } = useUi();
  const { state } = useBrowser();
  const [form, setForm] = useState(saved);
  const [port, setPort] = useState(String(saved.port));
  const [bootstrap, setBootstrap] = useState(saved.bootstrap.join("\n"));
  const [busy, setBusy] = useState(false);
  const [restart, setRestart] = useState(saved.privacy !== state.privacy);
  const bootstrapId = useId();

  const change = (part: Partial<Settings>) => setForm((old) => ({ ...old, ...part }));
  const portNumber = /^\d{1,5}$/.test(port) ? Number(port) : NaN;
  const portProblem = portNumber <= 65535 ? null : t.settings.portInvalid;

  const submit = async (event: React.FormEvent) => {
    event.preventDefault();
    if (portProblem) return;
    setBusy(true);
    try {
      await api.saveSettings({
        ...form,
        port: portNumber,
        quota: form.quota.trim(),
        torProxy: form.torProxy.trim(),
        bootstrap: bootstrap.split("\n").map((line) => line.trim()).filter(Boolean),
      });
      setRestart(true);
      toast(t.settings.saved);
      await onSaved();
    } catch (error) {
      fail(error);
    } finally {
      setBusy(false);
    }
  };

  return (
    <form onSubmit={submit}>
      <section aria-labelledby="settings-privacy">
        <h2 id="settings-privacy">{t.settings.privacy}</h2>
        <div className="levels" role="radiogroup" aria-labelledby="settings-privacy">
          {LEVELS.map((level) => (
            <label key={level} className="level">
              <input
                type="radio"
                name="privacy"
                checked={form.privacy === level}
                onChange={() => change({ privacy: level })}
              />
              <span>
                <strong>{t.privacy[level].name}</strong>
                {state.privacy === level && <span className="badge">{t.settings.active}</span>}
                <span className="hint">{t.privacy[level].body}</span>
              </span>
            </label>
          ))}
        </div>
      </section>

      <section aria-labelledby="settings-network">
        <h2 id="settings-network">{t.settings.network}</h2>
        <div className="grid-2">
          <Field
            label={t.settings.port}
            inputMode="numeric"
            value={port}
            hint={t.settings.portHint}
            problem={portProblem}
            onChange={(event) => setPort(event.target.value)}
          />
          <Field
            label={t.settings.quota}
            value={form.quota}
            hint={t.settings.quotaHint}
            onChange={(event) => change({ quota: event.target.value })}
          />
        </div>
        <div className="field">
          <label htmlFor={bootstrapId}>{t.settings.bootstrap}</label>
          <textarea
            id={bootstrapId}
            className="mono"
            rows={3}
            spellCheck={false}
            value={bootstrap}
            onChange={(event) => setBootstrap(event.target.value)}
          />
          <p className="hint">{t.settings.bootstrapHint}</p>
        </div>
        <Field
          label={t.settings.torProxy}
          value={form.torProxy}
          spellCheck={false}
          hint={t.settings.torProxyHint}
          onChange={(event) => change({ torProxy: event.target.value })}
        />
        <Switch
          label={t.settings.mdns}
          hint={t.settings.mdnsBody}
          checked={form.mdns}
          onChange={(mdns) => change({ mdns })}
        />
        <Switch
          label={t.settings.upnp}
          hint={t.settings.upnpBody}
          checked={form.upnp}
          onChange={(upnp) => change({ upnp })}
        />
      </section>

      <div className="save-bar">
        <p className="hint">{t.settings.restart}</p>
        {restart && (
          <button
            type="button"
            className="button"
            onClick={() => relaunch().catch(() => toast(t.settings.restartFailed))}
          >
            {t.settings.restartNow}
          </button>
        )}
        <button type="submit" className="button primary" disabled={busy || portProblem !== null}>
          {t.settings.save}
        </button>
      </div>
    </form>
  );
}

function IdentitySection({ encrypted }: { encrypted: boolean }) {
  const { t, toast, fail } = useUi();
  const { refreshState } = useBrowser();
  const [editing, setEditing] = useState(false);

  const save = async (password: string | null) => {
    try {
      await api.setIdentityPassword(password);
      await refreshState();
      setEditing(false);
      toast(password === null ? t.settings.passwordRemoved : t.settings.passwordSet);
    } catch (error) {
      fail(error);
    }
  };

  return (
    <section aria-labelledby="settings-identity">
      <h2 id="settings-identity">{t.settings.identity}</h2>
      <p className="with-icon">
        <Icon name={encrypted ? "lock" : "unlock"} />
        {encrypted ? t.settings.identityOn : t.settings.identityOff}
      </p>
      <div className="row">
        <button type="button" className="button" onClick={() => setEditing(true)}>
          {encrypted ? t.settings.changePassword : t.settings.setPassword}
        </button>
        {encrypted && (
          <button type="button" className="button quiet" onClick={() => void save(null)}>
            {t.settings.removePassword}
          </button>
        )}
      </div>
      {editing && <PasswordDialog onClose={() => setEditing(false)} onSave={save} />}
    </section>
  );
}

function PasswordDialog({ onClose, onSave }: { onClose: () => void; onSave: (password: string) => Promise<void> }) {
  const { t } = useUi();
  const [password, setPassword] = useState("");
  const [repeat, setRepeat] = useState("");
  const [busy, setBusy] = useState(false);
  const short = password.length < MIN_PASSWORD;
  const different = repeat !== "" && repeat !== password;

  return (
    <Dialog title={t.settings.identity} onClose={onClose}>
      <form
        className="stack"
        onSubmit={async (event) => {
          event.preventDefault();
          setBusy(true);
          await onSave(password);
          setBusy(false);
        }}
      >
        <SecretField
          label={t.settings.newPassword}
          value={password}
          autoComplete="new-password"
          hint={t.settings.passwordShort}
          onChange={(event) => setPassword(event.target.value)}
        />
        <Field
          label={t.settings.repeatPassword}
          type="password"
          value={repeat}
          autoComplete="new-password"
          problem={different ? t.settings.passwordMismatch : null}
          onChange={(event) => setRepeat(event.target.value)}
        />
        <p className="hint">{t.settings.identityLost}</p>
        <div className="dialog-actions">
          <button type="button" className="button" onClick={onClose}>
            {t.common.cancel}
          </button>
          <button type="submit" className="button primary" disabled={busy || short || repeat !== password}>
            {t.common.save}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
