import { useState } from "react";
import { useBrowser, useUi } from "../context";
import { Field, IconButton, Key, Skeleton } from "../components/controls";
import { api } from "../lib/api";

export function Network() {
  const { t, toast, fail, copy } = useUi();
  const { state, network, refreshNetwork } = useBrowser();
  const [address, setAddress] = useState("");
  const [busy, setBusy] = useState(false);

  const connect = async (event: React.FormEvent) => {
    event.preventDefault();
    setBusy(true);
    try {
      toast(t.network.connected(await api.connectPeer(address.trim())));
      setAddress("");
      await refreshNetwork();
    } catch (error) {
      fail(error);
    } finally {
      setBusy(false);
    }
  };

  const addresses = (list: string[], empty: string) =>
    list.length === 0 ? (
      <p className="hint">{empty}</p>
    ) : (
      <ul className="address-list">
        {list.map((a) => (
          <li key={a}>
            <code>{a}</code>
            <IconButton icon="copy" size={15} label={t.common.copyAddress} onClick={() => copy(a)} />
          </li>
        ))}
      </ul>
    );

  return (
    <div className="view">
      <h1>{t.views.network}</h1>
      <p className="intro">{t.network.intro}</p>
      {!network ? (
        <Skeleton rows={5} />
      ) : (
        <>
          <dl className="facts wide-facts">
            {state.address && (
              <div>
                <dt>{t.network.ownAddress}</dt>
                <dd>
                  <Key address={state.address} />
                  <p className="hint">{t.network.ownAddressBody}</p>
                </dd>
              </div>
            )}
            <div>
              <dt>{t.network.listening}</dt>
              <dd>{addresses(network.listening, t.network.listeningEmpty)}</dd>
            </div>
            <div>
              <dt>{t.network.external}</dt>
              <dd>{addresses(network.external, t.network.externalEmpty)}</dd>
            </div>
            <div>
              <dt>{t.network.dht}</dt>
              <dd>{network.dhtServer ? t.network.dhtServer : t.network.dhtClient}</dd>
            </div>
          </dl>

          <section aria-labelledby="network-peers">
            <h2 id="network-peers">
              {t.network.peers} <span className="count">{network.peers.length}</span>
            </h2>
            {network.peers.length === 0 ? (
              <p className="empty">{t.network.peersEmpty}</p>
            ) : (
              <div className="table-scroll">
                <table>
                  <thead>
                    <tr>
                      <th scope="col">{t.network.peerId}</th>
                      <th scope="col">{t.common.address}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {network.peers.map((peer) => (
                      <tr key={peer.id}>
                        <td>
                          <code title={peer.id}>{`${peer.id.slice(0, 8)}…${peer.id.slice(-8)}`}</code>
                        </td>
                        <td>
                          <code>{peer.address}</code>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
            <form className="pair-form" onSubmit={connect}>
              <Field
                label={t.network.connect}
                hint={t.network.connectHint}
                value={address}
                placeholder="/ip4/203.0.113.7/tcp/4001/p2p/12D3KooW…"
                spellCheck={false}
                autoComplete="off"
                onChange={(event) => setAddress(event.target.value)}
              />
              <button type="submit" className="button" disabled={busy || !address.trim()}>
                {t.network.connectAction}
              </button>
            </form>
          </section>
        </>
      )}
    </div>
  );
}
