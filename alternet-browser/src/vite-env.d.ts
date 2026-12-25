/// <reference types="vite/client" />
import "react";

interface ImportMetaEnv {
  /** Set only by `.env.demo`. */
  readonly VITE_DEMO?: string;
}

declare module "react" {
  interface CSSProperties {
    [variable: `--${string}`]: string | number | undefined;
  }
}
