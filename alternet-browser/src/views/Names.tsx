import { useState } from "react";
import { useBrowser, useUi } from "../context";
import { Field, IconButton, Key, Problem, Skeleton, Switch } from "../components/controls";
import { api, type NamesView } from "../lib/api";
import { isKey, NAME, SCHEME, splitAddress } from "../lib/address";
import { useLoad, useRefreshOnShow } from "../lib/useLoad";

export function Names() {
  const { t, toast, fail } = useUi();
  const { state, store, openSite } = useBrowser();
  const view = useLoad(api.getNames);
  useRefreshOnShow(view);

  /** Runs a change and loads the lists again. Returns whether it worked. */
  const run = async (action: () => Promise<void>, done?: () => void) => {
    try {
      await action();
      done?.();
      await view.reload();
      return true;
    } catch (error) {
      fail(error);
      return false;
    }
  };

  const saveName = (name: string, address: string) =>
    run(
      () => api.setName(name, address),
      () => {
        store.updateSite(address, { name });
        toast(t.names.saved(name));
      },
    );

  const removeName = (name: string, address: string) =>
    run(
      () => api.removeName(name),
      () => {
        store.updateSite(address, { name: null });
        toast(t.names.removed(name), { label: t.common.undo, run: () => void saveName(name, address) });
      },
    );

  if (view.error) {
    return (
      <div className="view">
        <Problem error={view.error} onRetry={view.reload} />
      </div>
    );
  }

  return (
    <div className="view">
      <h1>{t.views.names}</h1>
      <p className="intro">{t.names.intro}</p>
      {!view.data ? (
        <Skeleton rows={5} />
      ) : (
        <>
          <section aria-labelledby="names-own">
            <h2 id="names-own">{t.names.own}</h2>
            {view.data.names.length === 0 ? (
              <p className="empty">{t.names.ownEmpty}</p>
            ) : (
              <ul className="rows">
                {view.data.names.map(({ name, address }) => (
                  <li key={name}>
                    <button type="button" className="site-link" onClick={() => openSite(name)}>
                      {name}
                    </button>
                    <Key address={address} />
                    <IconButton
                      icon="trash"
                      label={`${t.common.remove}: ${name}`}
                      onClick={() => void removeName(name, address)}
                    />
                  </li>
                ))}
              </ul>
            )}
            <PairForm nameLabel={t.names.name} onSave={saveName} />
          </section>

          <section aria-labelledby="names-trusted">
            <h2 id="names-trusted">{t.names.trusted}</h2>
            <p className="hint">{t.names.trustedBody}</p>
            {view.data.trusted.length === 0 ? (
              <p className="empty">{t.names.trustedEmpty}</p>
            ) : (
              <ul className="rows">
                {view.data.trusted.map(({ address, name }) => (
                  <li key={address}>
                    {name ? (
                      <button type="button" className="site-link" onClick={() => openSite(address)}>
                        {name}
                      </button>
                    ) : (
                      <span className="none">{t.names.trustedNoName}</span>
                    )}
                    <Key address={address} />
                    <button
                      type="button"
                      className="button quiet"
                      onClick={() => void run(() => api.setTrusted(address, false))}
                    >
                      {t.names.stopTrust}
                    </button>
                  </li>
                ))}
              </ul>
            )}
            <PairForm onSave={(_, address) => run(() => api.setTrusted(address, true))} />
          </section>

          <section aria-labelledby="names-zones">
            <h2 id="names-zones">{t.names.zones}</h2>
            <p className="hint">
              {t.names.zonesBody(`${SCHEME}${view.data.zones.find((z) => z.address)?.name ?? "docs"}.ana`)}
            </p>
            <Zones zones={view.data.zones} onWithdraw={(name) => void run(() => api.setZone(name, null))} />
            {state.address && (
              <PairForm nameLabel={t.names.subname} onSave={(name, address) => run(() => api.setZone(name, address))} />
            )}
          </section>

          <section className="sharing" aria-label={t.names.sharing}>
            <Switch
              label={t.names.sharing}
              checked={view.data.shared}
              onChange={(on) => void run(() => api.setNamesShared(on))}
            />
            <div className="hint">
              <p>{t.names.sharingBody}</p>
              <p>{t.names.sharingOnBody}</p>
              <ul>
                {t.names.sharingList.map((item) => (
                  <li key={item}>{item}</li>
                ))}
              </ul>
              <p>{t.names.sharingRecall}</p>
            </div>
          </section>
        </>
      )}
    </div>
  );
}

function Zones({ zones, onWithdraw }: { zones: NamesView["zones"]; onWithdraw: (name: string) => void }) {
  const { t } = useUi();
  if (zones.length === 0) return <p className="empty">{t.names.zonesEmpty}</p>;
  return (
    <ul className="rows">
      {zones.map(({ name, address }) => (
        <li key={name}>
          <span className="address-name">{name}</span>
          {address ? <Key address={address} /> : <span className="none">{t.names.withdrawn}</span>}
          {address && (
            <button type="button" className="button quiet" onClick={() => onWithdraw(name)}>
              {t.names.withdraw}
            </button>
          )}
        </li>
      ))}
    </ul>
  );
}

/** Adds an address, with a name if `nameLabel` is given. */
function PairForm({
  nameLabel,
  onSave,
}: {
  nameLabel?: string;
  onSave: (name: string, address: string) => Promise<boolean>;
}) {
  const { t } = useUi();
  const [name, setName] = useState("");
  const [address, setAddress] = useState("");
  const { host } = splitAddress(address);
  const nameProblem = name && !NAME.test(name) ? t.names.invalidName : null;
  const addressProblem = address && !isKey(host) ? t.names.invalidAddress : null;
  const ready = isKey(host) && (!nameLabel || (name && !nameProblem));

  const submit = async (event: React.FormEvent) => {
    event.preventDefault();
    if (ready && (await onSave(name, host))) {
      setName("");
      setAddress("");
    }
  };

  return (
    <form className="pair-form" onSubmit={submit}>
      {nameLabel && (
        <Field
          label={nameLabel}
          value={name}
          spellCheck={false}
          autoComplete="off"
          problem={nameProblem}
          onChange={(event) => setName(event.target.value.toLowerCase())}
        />
      )}
      <Field
        label={t.names.address}
        value={address}
        placeholder="alter://…"
        spellCheck={false}
        autoComplete="off"
        problem={addressProblem}
        onChange={(event) => setAddress(event.target.value)}
      />
      <button type="submit" className="button" disabled={!ready}>
        {t.common.add}
      </button>
    </form>
  );
}
