import { useBrowser, useUi } from "../context";
import { formatBytes } from "../lib/format";
import { Icon } from "./Icon";

export function StatusBar() {
  const { t, lang } = useUi();
  const { state, network, scripts, visit } = useBrowser();
  const peers = network?.peers.length ?? 0;
  return (
    <footer className="statusbar">
      <button type="button" onClick={() => visit({ kind: "view", view: "network" })}>
        <span className="dot" data-on={peers > 0 || undefined} />
        {peers > 0 ? t.status.peers(peers) : t.status.noPeers}
      </button>
      <button type="button" onClick={() => visit({ kind: "view", view: "settings" })}>
        <Icon name="privacy" size={14} />
        {t.status.privacy(t.privacy[state.privacy].name)}
      </button>
      {!scripts && <span>{t.status.scriptsOff}</span>}
      {network && (
        <button type="button" className="statusbar-end" onClick={() => visit({ kind: "view", view: "library" })}>
          {t.status.storage(formatBytes(network.used, lang), formatBytes(network.quota, lang))}
        </button>
      )}
    </footer>
  );
}
