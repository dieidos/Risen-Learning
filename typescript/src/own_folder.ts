import { chmodSync, mkdirSync } from "node:fs";

/** The SDK's folder on this computer, made when missing: the person's alone. On Windows, the profile's own rights. */
export function ownFolder(folder: string): void {
  mkdirSync(folder, { recursive: true, mode: 0o700 });
  try { chmodSync(folder, 0o700); } catch { /* another person's folder: its own rights apply */ }
}
