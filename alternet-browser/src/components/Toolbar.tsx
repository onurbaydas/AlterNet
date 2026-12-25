import { useEffect, useState, type RefObject } from "react";
import { useBrowser, useUi } from "../context";
import { decodePath, hostLabel, isKey, joinAddress, shortKey } from "../lib/address";
import { toggleBookmark, useBookmarks } from "../lib/bookmarks";
import { entryOf, START, type Tab } from "../lib/tabs";
import { Icon } from "./Icon";
import { IconButton } from "./controls";
import { Seal } from "./Seal";

interface Props {
  tab: Tab;
  inputRef: RefObject<HTMLInputElement | null>;
  panelOpen: boolean;
  onTogglePanel: () => void;
}

/** Adds or removes the bookmark of the page shown in the tab. */
export function toggleTabBookmark(tab: Tab) {
  const entry = entryOf(tab);
  const opened = tab.load.opened;
  if (entry.kind !== "site" || !opened) return;
  toggleBookmark({
    address: opened.site.address,
    path: entry.path,
    title: tab.pageTitle || opened.site.title || shortKey(opened.site.address),
  });
}

export function Toolbar({ tab, inputRef, panelOpen, onTogglePanel }: Props) {
  const { t, copy } = useUi();
  const { store, visit, openSite } = useBrowser();
  const bookmarks = useBookmarks();
  const entry = entryOf(tab);
  const { opened, status } = tab.load;

  const full = entry.kind === "site" ? joinAddress(entry.host, decodePath(entry.path)) : "";
  const [text, setText] = useState(full);
  const [focused, setFocused] = useState(false);

  // The field follows the tab, but not while somebody is typing.
  useEffect(() => {
    if (document.activeElement !== inputRef.current) setText(full);
  }, [full, tab.id, inputRef]);

  const submit = (event: React.FormEvent) => {
    event.preventDefault();
    if (!text.trim()) return;
    inputRef.current?.blur();
    openSite(text);
  };

  const site = entry.kind === "site" ? entry : null;
  const name = site && (isKey(site.host) ? opened?.name : hostLabel(site.host));
  const bookmarked =
    site && opened
      ? bookmarks.some((b) => b.address === opened.site.address && b.path === site.path)
      : false;
  const encrypted = opened?.site.encrypted ?? false;

  return (
    <div className="toolbar">
      <nav className="toolbar-nav" aria-label={t.toolbar.navigation}>
        <IconButton icon="back" label={t.toolbar.back} disabled={tab.index === 0} onClick={() => store.go(-1)} />
        <IconButton
          icon="forward"
          label={t.toolbar.forward}
          disabled={tab.index >= tab.entries.length - 1}
          onClick={() => store.go(1)}
        />
        {status === "loading" ? (
          <IconButton icon="close" label={t.toolbar.stop} onClick={() => store.stop()} />
        ) : (
          <IconButton icon="reload" label={t.toolbar.reload} disabled={!site} onClick={() => store.reload()} />
        )}
        <IconButton icon="home" label={t.toolbar.home} onClick={() => visit(START)} />
      </nav>

      <form className="address" onSubmit={submit} data-focused={focused || undefined}>
        {opened ? (
          <button
            type="button"
            className="address-state"
            data-encrypted={encrypted || undefined}
            aria-label={encrypted ? t.toolbar.encrypted : t.toolbar.signed}
            title={encrypted ? t.toolbar.encrypted : t.toolbar.signed}
            aria-expanded={panelOpen}
            onClick={onTogglePanel}
          >
            <Icon name={encrypted ? "unlock" : "signed"} size={17} />
            <Seal address={opened.site.address} size={18} />
          </button>
        ) : (
          <span className="address-state">
            <Icon name="discover" size={17} />
          </span>
        )}
        <div className="address-field">
          <input
            ref={inputRef}
            value={text}
            aria-label={t.toolbar.addressBar}
            placeholder={t.toolbar.placeholder}
            spellCheck={false}
            autoComplete="off"
            autoCapitalize="off"
            onChange={(event) => setText(event.target.value)}
            onFocus={(event) => {
              setFocused(true);
              event.target.select();
            }}
            onBlur={() => {
              setFocused(false);
              setText(full);
            }}
            onKeyDown={(event) => {
              if (event.key === "Escape") event.currentTarget.blur();
            }}
          />
          {site && !focused && (
            <div className="address-shown" aria-hidden="true">
              <span className={name ? "address-name" : "address-key"}>{name ?? shortKey(site.host)}</span>
              {site.path !== "/" && <span className="address-path">{decodePath(site.path)}</span>}
            </div>
          )}
        </div>
        {opened?.via && (
          <span className="via">{t.toolbar.sharedBy(opened.via.name ?? shortKey(opened.via.address))}</span>
        )}
        {site && (
          <IconButton
            icon="copy"
            label={t.common.copyAddress}
            onClick={() => copy(joinAddress(opened?.site.address ?? site.host, site.path))}
          />
        )}
        {opened && (
          <IconButton
            icon="star"
            label={bookmarked ? t.toolbar.unbookmark : t.toolbar.bookmark}
            pressed={bookmarked}
            filled={bookmarked}
            onClick={() => toggleTabBookmark(tab)}
          />
        )}
      </form>

      <IconButton icon="panel" label={t.toolbar.panel} pressed={panelOpen} disabled={!opened} onClick={onTogglePanel} />
    </div>
  );
}
