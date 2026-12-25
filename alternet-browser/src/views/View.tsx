import type { ViewId } from "../lib/tabs";
import { Boards } from "./Boards";
import { Discover } from "./Discover";
import { Library } from "./Library";
import { Names } from "./Names";
import { Network } from "./Network";
import { Publish } from "./Publish";
import { SettingsView } from "./Settings";
import { Start } from "./Start";

/** The built-in pages. `arg` is the tag in Discover and the board or topic in Boards. */
export function View({ view, arg }: { view: ViewId; arg?: string }) {
  switch (view) {
    case "start":
      return <Start />;
    case "discover":
      return <Discover key={arg} tag={arg ?? ""} />;
    case "boards":
      return <Boards arg={arg ?? ""} />;
    case "publish":
      return <Publish />;
    case "names":
      return <Names />;
    case "library":
      return <Library />;
    case "network":
      return <Network />;
    case "settings":
      return <SettingsView />;
  }
}
