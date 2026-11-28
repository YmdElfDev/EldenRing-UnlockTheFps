"""Verify the release packages against the public commit without loading the DLL."""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import subprocess
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
MOD = "UnlockTheFps"
INITIALIZER = "unlock_the_fps_init"


def require(value, message):
    if not value:
        raise ValueError(message)


def files(path, top):
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    require(Path(str(path) + ".sha256").read_text("ascii").split() == [digest, path.name],
            f"Incorrect checksum for {path.name}")
    result = {}
    with zipfile.ZipFile(path) as archive:
        for entry in archive.infolist():
            name = entry.filename.rstrip("/")
            parts = PurePosixPath(name).parts
            require(parts and parts[0] == top and "/".join(parts) == name and
                    ".." not in parts and "\\" not in name and ":" not in name,
                    f"Invalid archive path: {name}")
            if entry.is_dir():
                continue
            member = "/".join(parts[1:])
            require(member and member not in result, f"Duplicate file: {name}")
            result[member] = archive.read(entry)
    require(len({n.casefold() for n in result}) == len(result), "Case-colliding paths")
    return result


def check_commit(files, commit):
    def git(*args, data=None):
        return subprocess.check_output(["git", *args], cwd=ROOT, input=data)
    require(commit == git("rev-parse", "HEAD").decode().strip(), "Wrong source commit")
    tracked = {}
    for record in git("ls-tree", "-rz", "HEAD").split(b"\0"):
        if record:
            meta, name = record.split(b"\t", 1)
            mode, kind, oid = meta.split()
            require(mode in (b"100644", b"100755") and kind == b"blob", "Unexpected Git entry")
            tracked[name.decode()] = oid.decode()
    require(files.keys() == tracked.keys(), "Source ZIP differs from the Git inventory")
    for name, data in files.items():
        oid = hashlib.sha1(b"blob " + str(len(data)).encode() + b"\0" + data).hexdigest()
        if oid != tracked[name]:
            oid = git("hash-object", "--path=" + name, "--stdin", data=data).decode().strip()
        require(oid == tracked[name], f"Source differs from the release commit: {name}")


def verify(dist):
    version = tomllib.loads((ROOT / "Cargo.toml").read_text("utf-8"))["package"]["version"]
    prefix = f"{MOD}-v{version}"
    runtime = files(dist / f"{prefix}-win64.zip", MOD if MOD == "UnlockTheFps" else f"{MOD}-{version}")
    source_name = f"{prefix}-source.zip"
    source = files(dist / source_name, f"{prefix}-source")
    info = json.loads(runtime["BUILD_INFO.json"])
    require(info["version"] == version and info["source_tag"] == f"v{version}" and
            info["source_archive"] == source_name, "Inconsistent build information")
    profile = tomllib.loads(runtime[MOD + ".me3"].decode("utf-8-sig"))
    native, = profile["natives"]
    require(profile["start_online"] is False and native["load_early"] is True and
            native["initializer"]["function"] == INITIALIZER, "Invalid ME3 profile")
    dll = ("" if MOD == "UnlockTheFps" else "natives/") + MOD + ".dll"
    require(native["path"] == dll and dll[:-4] + ".ini" in runtime, "Invalid install layout")
    require(info["dll"]["sha256"].lower() == hashlib.sha256(runtime[dll]).hexdigest(),
            "DLL differs from build information")
    require(runtime["Rust-COPYRIGHT-library.html"] == source["third_party/Rust-COPYRIGHT-library.html"],
            "Rust notices differ between archives")
    license_name = "LICENSE" if MOD == "UnlockTheFps" else "LICENSE.txt"
    require(runtime[license_name] == source["LICENSE"], "License differs between archives")
    metadata = tomllib.loads(source["Cargo.toml"].decode("utf-8-sig"))["package"]
    require(metadata["version"] == version and metadata["license"] == "GPL-3.0-only",
            "Source version or license mismatch")
    if (ROOT / ".git").exists():
        check_commit(source, info["source_commit"])
    print(f"{prefix}: {len(runtime)} runtime files, {len(source)} source files, SHA-256 verified")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dist", nargs="?", type=Path, default=ROOT / "dist")
    verify(parser.parse_args().dist)
