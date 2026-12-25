import { useState } from "react";
import { useUi } from "../context";
import { api, toApiError, type AppState } from "../lib/api";
import { SecretField } from "./controls";
import { Logo } from "./Logo";

export function StartingScreen() {
  const { t } = useUi();
  return (
    <main className="boot" role="status">
      <Logo size={64} />
      <h1>{t.boot.starting}</h1>
      <p>{t.boot.startingBody}</p>
      <span className="spinner large" />
    </main>
  );
}

export function UnlockScreen({ onState }: { onState: (state: AppState) => void }) {
  const { t, fail } = useUi();
  const [password, setPassword] = useState("");
  const [wrong, setWrong] = useState(false);
  const [busy, setBusy] = useState(false);

  const submit = async (event: React.FormEvent) => {
    event.preventDefault();
    setBusy(true);
    try {
      onState(await api.start(password));
    } catch (error) {
      setBusy(false);
      if (toApiError(error).code === "wrong_passphrase") setWrong(true);
      else fail(error);
    }
  };

  return (
    <main className="boot">
      <Logo size={64} />
      <h1>{t.boot.unlockTitle}</h1>
      <p>{t.boot.unlockBody}</p>
      <form onSubmit={submit}>
        <SecretField
          label={t.boot.password}
          autoComplete="current-password"
          autoFocus
          value={password}
          problem={wrong ? t.boot.wrongPassword : null}
          onChange={(event) => {
            setPassword(event.target.value);
            setWrong(false);
          }}
        />
        <button type="submit" className="button primary wide" disabled={!password || busy}>
          {t.boot.unlock}
        </button>
      </form>
    </main>
  );
}

export function FailedScreen({ error, onState }: { error: string | null; onState: (state: AppState) => void }) {
  const { t, fail } = useUi();
  const [busy, setBusy] = useState(false);
  const retry = () => {
    setBusy(true);
    api
      .start(null)
      .then(onState, fail)
      .finally(() => setBusy(false));
  };
  return (
    <main className="boot" role="alert">
      <Logo size={64} />
      <h1>{t.boot.failed}</h1>
      {error && <p className="technical">{error}</p>}
      <button type="button" className="button primary" disabled={busy} onClick={retry}>
        {t.common.retry}
      </button>
    </main>
  );
}
