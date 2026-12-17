"""Remove build-machine paths from local CycloneDX references before signing."""
import base64
import csv
import hashlib
import io
import json
from pathlib import Path
import sys
import zipfile


def digest(data):
    return "sha256=" + base64.urlsafe_b64encode(hashlib.sha256(data).digest()).decode().rstrip("=")


def clean(value, root):
    if isinstance(value, dict):
        return {key: clean(item, root) for key, item in value.items()}
    if isinstance(value, list):
        return [clean(item, root) for item in value]
    if isinstance(value, str):
        if value.startswith("pkg:cargo/") and "?download_url=file://" in value:
            return value.split("?download_url=", 1)[0]
        return value.replace("path+" + root.as_uri() + "/", "workspace:")
    return value


def prepare(path, root):
    with zipfile.ZipFile(path) as wheel:
        entries = wheel.infolist()
        data = {entry.filename: wheel.read(entry) for entry in entries}
    if len(data) != len(entries):
        raise ValueError("Duplicate wheel entry")
    record, = (name for name in data if name.endswith(".dist-info/RECORD"))
    rows = list(csv.reader(io.StringIO(data[record].decode())))
    if {r[0] for r in rows} != set(data) or len(rows) != len(data):
        raise ValueError("Incomplete wheel RECORD")
    inventory = False
    for row in rows:
        name, signature, size = row
        if name == record:
            continue
        body = data[name]
        if signature != digest(body) or size != str(len(body)):
            raise ValueError("Invalid input RECORD for " + name)
        if ".dist-info/sboms/" in name and name.endswith(".cyclonedx.json"):
            inventory = True
            body = json.dumps(clean(json.loads(body), root), indent=2).encode() + b"\n"
            if b"file://" in body:
                raise ValueError("Unresolved local URI in SBOM")
            data[name] = body
            row[1:] = [digest(body), str(len(body))]
        normalized = body.replace(b"\\", b"/")
        if b"~/work/" in normalized or b"/build/projects/" in normalized:
            raise ValueError("Residual build path in " + name)
        for folder in (root, Path.home()):
            if any(part.encode() in body for part in (str(folder), folder.as_posix(), folder.as_uri())):
                raise ValueError("Build path in " + name)
    if not inventory:
        raise ValueError("Missing CycloneDX inventory")
    out = io.StringIO(newline="")
    csv.writer(out, lineterminator="\n").writerows(rows)
    data[record] = out.getvalue().encode()
    temporary = path.with_suffix(".tmp")
    with zipfile.ZipFile(temporary, "x") as wheel:
        for entry in entries:
            wheel.writestr(entry, data[entry.filename])
    temporary.replace(path)


if __name__ == "__main__":
    prepare(Path(sys.argv[1]), Path.cwd().resolve())
