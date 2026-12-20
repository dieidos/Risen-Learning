/** Scopes asked of the Dieidos consent page: Read & Write. Decide & Deliberate are served by the dieidos plugin, in your AI tool. */
export const BLACKBOARD_SCOPES = "blackboard.read blackboard.write";

export function requestedScopes(extra: readonly string[] | undefined): string {
  if (extra === undefined) return BLACKBOARD_SCOPES;
  if (!Array.isArray(extra) || extra.length > 32) throw new Error("Invalid additional OAuth scopes");
  const scopes = new Set(BLACKBOARD_SCOPES.split(" "));
  for (let i = 0; i < extra.length; i++) {
    const scope = extra[i];
    if (!Object.hasOwn(extra, i) || typeof scope !== "string" || !/^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$/.test(scope)) {
      throw new Error("Invalid additional OAuth scope");
    }
    scopes.add(scope);
  }
  return [...scopes].join(" ");
}

export function requireGrant(granted: unknown, requested: string): void {
  if (typeof granted !== "string" || granted.split(" ").sort().join(" ") !== requested.split(" ").sort().join(" ")) {
    throw new Error("Application permissions were not granted");
  }
}
