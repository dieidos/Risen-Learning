import { chmodSync, mkdirSync, statSync } from "node:fs";

/** The SDK's folder on this computer, made when missing: the person's alone. On Windows, the profile's own rights. */
export function ownFolder(folder: string): void {
  mkdirSync(folder, { recursive: true, mode: 0o700 });
  if (process.platform !== "win32") {
    // Restrict access without restoring permissions the owner has removed.
    const mode = statSync(folder).mode & 0o777;
    if (mode & 0o077) chmodSync(folder, mode & 0o700);
  }
}
