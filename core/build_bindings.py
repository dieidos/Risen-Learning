"""Build the core's two bindings and lay them beside the packages that load them. Run from anywhere.

    python core/build_bindings.py

- Python: `core/python` (pyo3, abi3) → `python/risen_learning/_core.pyd` (`.so` elsewhere);
- TypeScript: `core/node` → `typescript/native/` (Node-API).

Build with stable Rust and the committed lockfiles, as in CI.

Both outputs are git-ignored: they are built, never committed. The vectors are rewritten too, from the core itself.
"""

import pathlib
import shutil
import subprocess
import sys

CORE = pathlib.Path(__file__).resolve().parent
SDK = CORE.parent


def run(*cmd, cwd):
    print("  $", " ".join(map(str, cmd)))
    subprocess.run(cmd, cwd=cwd, check=True)


def main() -> int:
    run("cargo", "build", "--release", cwd=CORE / "python")
    built = next(p for name in ("_core.dll", "lib_core.so", "lib_core.dylib")
                 if (p := CORE / "python" / "target" / "release" / name).exists())
    target = SDK / "python" / "risen_learning" / ("_core.pyd" if built.suffix == ".dll" else "_core.so")
    shutil.copyfile(built, target)
    print(f"  → {target.relative_to(SDK)}")

    run("node", "build-native.js", cwd=SDK / "typescript")

    for example, name in (("vectors", "probe-fingerprints-v1.json"), ("passages", "probe-passages-v1.json"),
                          ("map", "probe-map-v1.json")):
        vectors = SDK / "vectors" / name
        out = subprocess.run(["cargo", "run", "-q", "--example", example], cwd=CORE, check=True, capture_output=True)
        vectors.write_bytes(out.stdout.replace(b"\r\n", b"\n"))
        print(f"  → {vectors.relative_to(SDK)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
