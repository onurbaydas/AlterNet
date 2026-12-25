import { useBrowser, useUi } from "../context";
import { isDark } from "../lib/theme";
import { entryOf, useTabs, type ViewId } from "../lib/tabs";
import { Icon, type IconName } from "./Icon";
import { Logo } from "./Logo";

const ITEMS: { view: ViewId; icon: IconName }[] = [
  { view: "discover", icon: "discover" },
  { view: "boards", icon: "boards" },
  { view: "names", icon: "names" },
  { view: "library", icon: "library" },
  { view: "publish", icon: "publish" },
  { view: "network", icon: "network" },
  { view: "settings", icon: "settings" },
];

export function Rail() {
  const { t, theme, setTheme } = useUi();
  const { store, visit } = useBrowser();
  const { tabs, active } = useTabs(store);
  const tab = tabs.find((x) => x.id === active);
  const entry = tab && entryOf(tab);
  const current = entry?.kind === "view" ? entry.view : null;
  const dark = isDark(theme);

  const go = (view: ViewId) => (event: React.MouseEvent) => {
    const next = { kind: "view", view } as const;
    if (event.ctrlKey || event.metaKey) store.open(next);
    else visit(next);
  };

  return (
    <nav className="rail" aria-label={t.toolbar.sections}>
      <button
        type="button"
        className="rail-home"
        aria-label={t.toolbar.home}
        title={t.toolbar.home}
        aria-current={current === "start" ? "page" : undefined}
        onClick={go("start")}
      >
        <Logo size={26} />
      </button>
      {ITEMS.map(({ view, icon }) => (
        <button
          key={view}
          type="button"
          className="rail-item"
          aria-current={current === view ? "page" : undefined}
          onClick={go(view)}
        >
          <Icon name={icon} size={20} />
          <span>{t.views[view]}</span>
        </button>
      ))}
      <button
        type="button"
        className="rail-theme icon-button"
        aria-label={dark ? t.toolbar.toLight : t.toolbar.toDark}
        title={dark ? t.toolbar.toLight : t.toolbar.toDark}
        onClick={() => setTheme(dark ? "light" : "dark")}
      >
        <Icon name={dark ? "sun" : "moon"} />
      </button>
    </nav>
  );
}
