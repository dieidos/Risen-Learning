"""Publish only the archives that were tried; resume only where the registry has their exact bytes."""
import base64
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import time
import tomllib
from urllib.error import HTTPError
from urllib.request import Request, urlopen

SDK = "risen-learning"
CRATES = {"dieidos": "dieidos", "risen-learning-core": "core", SDK: "rust"}
ARCHIVES = (".crate", ".whl", ".tar.gz", ".tgz")


def require(ok, label):
    if not ok:
        raise SystemExit(f"Release stopped: {label}. Check the registry and the original run before retrying.")


def metadata(url):
    request = Request(url, headers={"User-Agent": "dieidos-release (https://github.com/dieidos/Risen-Learning)"})
    try:
        with urlopen(request, timeout=30) as reply:
            require(reply.status == 200 and reply.url == url, "unexpected registry response")
            result = json.load(reply)
            require(isinstance(result, dict), "invalid registry metadata")
            return result
    except HTTPError as error:
        if error.code == 404 and error.url == url:
            return None
        raise


def version(manifest, name):
    v = manifest["version"]
    require(manifest["name"] == name and re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", v), "unexpected package identity")
    return v


def tried(folder="tried"):
    """The trial prints one number for the archives it installed. A person sets it on the release environment before
    approving: without it, or with any other archive, nothing is published."""
    files = sorted((f for f in Path(folder).iterdir() if f.name.endswith(ARCHIVES)), key=lambda f: f.name)
    kinds = [sum(f.name.endswith(kind) for f in files) for kind in ARCHIVES]
    require(kinds == [3, 4, 1, 1], "expected three crates, four wheels, one source distribution and one npm archive")
    lines = "".join(f"{hashlib.sha256(f.read_bytes()).hexdigest()}  {f.name}\n" for f in files)
    require(os.environ.get("TRIED", "").strip() == hashlib.sha256(lines.encode()).hexdigest(),
            "these archives are not the ones that were tried (variable TRIED of the release environment)")


def crate_version(name):
    return version(tomllib.loads(Path(CRATES[name], "Cargo.toml").read_text("utf8"))["package"], name)


def crate(name):
    v = crate_version(name)
    # Cargo embeds the source revision. Repackage the exact checkout, using the same lock as publish.
    subprocess.run(["cargo", "package", "--locked", "--no-verify", "-p", name], check=True)
    digest = hashlib.sha256(Path("target/package", f"{name}-{v}.crate").read_bytes()).hexdigest()
    # The archive kept before the approval is the one that was tried.
    prepared = Path("prepared", f"{name}-{v}.crate")
    require(digest == hashlib.sha256(prepared.read_bytes()).hexdigest(), f"{name} differs from the archive that was tried")
    return not crate_online(name, v, digest)


def crate_online(name, v, digest):
    remote = metadata(f"https://crates.io/api/v1/crates/{name}/{v}")
    if remote is None:
        return False
    entry = remote["version"]
    require(entry["crate"] == name and entry["num"] == v and entry["yanked"] is False, f"{name} identity or status")
    require(entry["checksum"] == digest, f"{name} checksum conflict")
    return True


def pypi():
    manifest = tomllib.loads(Path("python/pyproject.toml").read_text("utf8"))
    v = version(manifest["project"], SDK)
    files = {f.name: f for f in Path("dist").iterdir()}
    stem = f"risen_learning-{v}"
    source = stem + ".tar.gz"
    require(source in files and len(files) == 5 and all(
        f.is_file() and not f.is_symlink() and (n == source or (n.startswith(stem + "-") and n.endswith(".whl")))
        for n, f in files.items()), "expected four wheels and the source distribution")
    remote = metadata(f"https://pypi.org/pypi/{SDK}/{v}/json")
    if remote is not None:
        info = remote["info"]
        require(info["name"] == SDK and info["version"] == v and remote["urls"], "PyPI identity or empty release")
        for entry in remote["urls"]:
            name = entry["filename"]
            require(name in files and entry["yanked"] is False, "unexpected or withdrawn PyPI file")
            digest = hashlib.sha256(files.pop(name).read_bytes()).hexdigest()
            require(entry["digests"]["sha256"] == digest, f"PyPI checksum conflict for {name}")
    # Re-run failed jobs in the original run so the wheels retain their exact hashes.
    if files:
        pending = Path("pending")
        pending.mkdir()
        for f in files.values():
            shutil.copyfile(f, pending / f.name)
    return bool(files)


def npm():
    v = version(json.loads(Path("typescript/package.json").read_text("utf8")), SDK)
    archive, = Path(".").glob("risen-learning-*.tgz")
    require(archive.name == f"{SDK}-{v}.tgz", "unexpected npm archive")
    with tarfile.open(archive, "r:gz") as tgz:
        require(version(json.load(tgz.extractfile("package/package.json")), SDK) == v, "npm version mismatch")
    remote = metadata(f"https://registry.npmjs.org/{SDK}/{v}")
    if remote is None:
        return True
    require(version(remote, SDK) == v and not remote.get("deprecated"), "npm identity or status")
    digest = base64.b64encode(hashlib.sha512(archive.read_bytes()).digest()).decode()
    require(remote["dist"]["integrity"] == "sha512-" + digest, "npm integrity conflict")
    return False


def online():
    """After the last upload: every registry gives the very bytes that were tried; PyPI alone for a Python release."""
    every = os.environ.get("PACKAGES") != "python"
    for attempt in range(20):  # a registry can take a few minutes to show a new version
        missing = [name for name in CRATES if every and not crate_online(name, v := crate_version(name), hashlib.sha256(
            Path("prepared", f"{name}-{v}.crate").read_bytes()).hexdigest())]
        shutil.rmtree("pending", ignore_errors=True)
        missing += ["PyPI"] * pypi() + ["npm"] * (every and npm())
        if not missing:
            return
        time.sleep(15)
    require(False, "not online yet: " + ", ".join(missing))


if __name__ == "__main__":
    target, = sys.argv[1:]
    if target in ("tried", "online"):
        tried() if target == "tried" else online()
        sys.exit(print(target, "archives verified"))
    publish = pypi() if target == "pypi" else npm() if target == "npm" else crate(target)
    print(target, "publication pending" if publish else "already published, identical content verified")
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf8") as output:
        print("publish=" + str(publish).lower(), file=output)
