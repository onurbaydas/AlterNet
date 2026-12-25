import { useState } from "react";
import { useUi } from "../context";
import { api, type AppRun, type AppView, type Capability } from "../lib/api";
import { useLoad } from "../lib/useLoad";
import { Dialog } from "./Dialog";
import { Icon } from "./Icon";
import { Problem, Skeleton, Switch } from "./controls";

/** Apps whose permissions were answered since AlterNet started. */
const answered = new Set<string>();

export function AppPanel({ address }: { address: string }) {
  const app = useLoad(() => api.appInfo(address), address);
  if (app.error) return <Problem error={app.error} onRetry={app.reload} />;
  if (!app.data) return <Skeleton />;
  return <Runner address={address} app={app.data} reload={app.reload} />;
}

function Runner({ address, app, reload }: { address: string; app: AppView; reload: () => Promise<void> }) {
  const { t, lang, fail } = useUi();
  const [input, setInput] = useState("");
  const [asking, setAsking] = useState(false);
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<AppRun | null>(null);

  const run = async () => {
    setRunning(true);
    setResult(null);
    try {
      setResult(await api.runApp(address, input));
    } catch (error) {
      fail(error);
    } finally {
      setRunning(false);
    }
  };

  const grant = async (capabilities: Capability[]) => {
    try {
      await api.setAppPermissions(address, capabilities);
      answered.add(address);
      await reload();
      return true;
    } catch (error) {
      fail(error);
      return false;
    }
  };

  const start = () => {
    const undecided = app.capabilities.length > 0 && app.granted.length === 0 && !answered.has(address);
    if (undecided) setAsking(true);
    else void run();
  };

  return (
    <>
      <header>
        <h3>{app.name}</h3>
        {app.version && <p className="hint">{t.app.version(app.version)}</p>}
        {app.description && <p className="site-description">{app.description}</p>}
      </header>

      <form
        className="stack"
        onSubmit={(event) => {
          event.preventDefault();
          start();
        }}
      >
        <label className="field">
          {t.app.input}
          <textarea
            rows={4}
            value={input}
            placeholder={t.app.inputPlaceholder}
            onChange={(event) => setInput(event.target.value)}
          />
        </label>
        <button type="submit" className="button primary wide" disabled={running}>
          {running ? t.app.running : t.app.run}
        </button>
      </form>

      {result && (
        <section aria-live="polite">
          <h4>{t.app.output}</h4>
          {result.status !== 0 && (
            <p className="hint problem">
              <Icon name="alert" size={15} /> {t.app.status(result.status)}
            </p>
          )}
          <pre className="output">{result.output || t.app.noOutput}</pre>
          <p className="hint">{t.app.fuel(result.fuelUsed.toLocaleString(lang))}</p>
          {result.log.length > 0 && (
            <>
              <h4>{t.app.log}</h4>
              <pre className="output log">{result.log.join("\n")}</pre>
            </>
          )}
        </section>
      )}

      <section>
        <h4>{t.app.permissions}</h4>
        {app.capabilities.length === 0 && <p className="hint">{t.app.noPermissions}</p>}
        {app.capabilities.map((c) => (
          <Switch
            key={c}
            label={t.capabilities[c].name}
            hint={t.capabilities[c].body}
            checked={app.granted.includes(c)}
            onChange={(on) => void grant(on ? [...app.granted, c] : app.granted.filter((g) => g !== c))}
          />
        ))}
      </section>

      {asking && (
        <PermissionDialog
          app={app}
          onClose={() => setAsking(false)}
          onAccept={async (capabilities) => {
            setAsking(false);
            if (await grant(capabilities)) await run();
          }}
        />
      )}
    </>
  );
}

function PermissionDialog({
  app,
  onClose,
  onAccept,
}: {
  app: AppView;
  onClose: () => void;
  onAccept: (capabilities: Capability[]) => void;
}) {
  const { t } = useUi();
  const [chosen, setChosen] = useState<Capability[]>([]);
  return (
    <Dialog title={t.app.askTitle(app.name)} onClose={onClose}>
      <p>{t.app.askBody}</p>
      {app.capabilities.map((c) => (
        <Switch
          key={c}
          label={t.capabilities[c].name}
          hint={t.capabilities[c].body}
          checked={chosen.includes(c)}
          onChange={(on) => setChosen(on ? [...chosen, c] : chosen.filter((x) => x !== c))}
        />
      ))}
      <div className="dialog-actions">
        <button type="button" className="button" onClick={onClose}>
          {t.common.cancel}
        </button>
        <button type="button" className="button primary" onClick={() => onAccept(chosen)}>
          {t.app.askRun}
        </button>
      </div>
    </Dialog>
  );
}
