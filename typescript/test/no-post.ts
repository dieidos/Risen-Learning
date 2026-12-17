// Loaded first (`node -r`) by the suites that do not test the post: they never reach a real post of this computer —
// the shared configuration they see is absent.
import { tmpdir } from "node:os";
import { join } from "node:path";

process.env.DIEIDOS_DESKTOP_CONFIG = join(tmpdir(), "risen-learning-tests-no-post", "desktop.json");
