import { useRef } from "react";
import { useBrowser, useUi } from "../context";
import type { Strings } from "../i18n";
import { hostLabel } from "../lib/address";
import { entryOf, useTabs, type Tab } from "../lib/tabs";
import { Icon } from "./Icon";
import { Logo } from "./Logo";
import { Seal } from "./Seal";

export function tabTitle(tab: Tab, t: Strings): string {
  const entry = entryOf(tab);
  if (entry.kind === "view") return t.views[entry.view];
  return (
    tab.pageTitle || tab.load.opened?.site.title || tab.load.locked?.title || hostLabel(entry.host)
  );
}

export function TabStrip() {
  const { t } = useUi();
  const { store } = useBrowser();
  const { tabs, active } = useTabs(store);
  const list = useRef<HTMLDivElement>(null);

  const onKeyDown = (event: React.KeyboardEvent, id: number) => {
    const move = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
    if (move) {
      if (event.altKey) return;
      event.preventDefault();
      store.cycle(move);
      requestAnimationFrame(() => list.current?.querySelector<HTMLElement>("[aria-selected='true']")?.focus());
    } else if (event.key === "Delete") {
      event.preventDefault();
      store.close(id);
      requestAnimationFrame(() => list.current?.querySelector<HTMLElement>("[aria-selected='true']")?.focus());
    }
  };

  return (
    <div className="tabstrip">
      <div className="tablist" role="tablist" aria-label={t.tabs.list} ref={list}>
        {tabs.map((tab) => {
          const title = tabTitle(tab, t);
          const selected = tab.id === active;
          const address = tab.load.opened?.site.address;
          return (
            <div key={tab.id} className="tab" data-active={selected || undefined} role="presentation">
              <button
                type="button"
                role="tab"
                id={`tab-${tab.id}`}
                aria-selected={selected}
                aria-controls={`panel-${tab.id}`}
                tabIndex={selected ? 0 : -1}
                title={title}
                onClick={() => store.activate(tab.id)}
                onAuxClick={(event) => event.button === 1 && store.close(tab.id)}
                onKeyDown={(event) => onKeyDown(event, tab.id)}
              >
                {tab.load.status === "loading" ? (
                  <span className="spinner" />
                ) : address ? (
                  <Seal address={address} size={16} />
                ) : (
                  <Logo size={16} />
                )}
                <span className="tab-title">{title}</span>
              </button>
              <button
                type="button"
                className="tab-close"
                tabIndex={selected ? 0 : -1}
                aria-label={t.tabs.close(title)}
                onClick={() => store.close(tab.id)}
              >
                <Icon name="close" size={14} />
              </button>
            </div>
          );
        })}
      </div>
      <button type="button" className="icon-button" aria-label={t.tabs.new} title={t.tabs.new} onClick={() => store.open()}>
        <Icon name="plus" />
      </button>
    </div>
  );
}
