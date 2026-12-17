// Only load a library shipped in this package. No search of PATH or downloads.
import { createRequire } from "node:module";
import { existsSync } from "node:fs";
import { join } from "node:path";

let loaded: unknown;

export function loadNative<T>(): T {
  if (!loaded) {
    const target = process.platform + "-" + process.arch;
    const file = join(__dirname, "..", "..", "native", target + ".node");
    if (!existsSync(file)) {
      throw new Error("Missing risen-learning native binding for " + target +
        ". Install the package for a supported platform. From source, run npm run build:native.");
    }
    loaded = createRequire(__filename)(file);
  }
  return loaded as T;
}
