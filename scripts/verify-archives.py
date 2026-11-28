"""Verify the release packages against the public commit without loading the DLL."""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import struct
import subprocess
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
MOD = "UnlockTheFps"
INITIALIZER = "unlock_the_fps_init"

EXPORTS = {"DllMain", INITIALIZER}
PLAYER_FILES = {
    "UnlockTheFps.me3": "packaging/UnlockTheFps.me3",
    "README.txt": "packaging/release/QUICKSTART.txt",
    "natives/UnlockTheFps.ini": "UnlockTheFps.ini",
    "docs/README.md": "packaging/release/README.md",
    "docs/README.zh-CN.md": "packaging/release/README.zh-CN.md",
    "docs/RELEASE_NOTES.md": "RELEASE_NOTES.md",
    "licenses/LICENSE": "LICENSE",
    "licenses/NOTICE": "NOTICE",
    "licenses/Rust-COPYRIGHT-library.html": "third_party/Rust-COPYRIGHT-library.html",
    "licenses/THIRD_PARTY_NOTICES.md": "THIRD_PARTY_NOTICES.md",
    "licenses/LICENSES/uberhalit-MIT.txt": "LICENSES/uberhalit-MIT.txt",
    "licenses/LICENSES/UnlockTheFps-MIT.txt": "LICENSES/UnlockTheFps-MIT.txt",
    "licenses/LICENSE.md": "LICENSE.md",
    "natives/UnlockTheFps.zh-CN.ini": "UnlockTheFps.zh-CN.ini",
}


def require(value, message):
    if not value:
        raise ValueError(message)


def files(path, top):
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    require(Path(str(path) + ".sha256").read_text("ascii").split() == [digest, path.name],
            f"Incorrect checksum for {path.name}")
    result = {}
    directories = set()
    with zipfile.ZipFile(path) as archive:
        for entry in archive.infolist():
            name = entry.filename.rstrip("/")
            parts = PurePosixPath(name).parts
            require(parts and parts[0] == top and "/".join(parts) == name and
                    ".." not in parts and "\\" not in name and ":" not in name,
                    f"Invalid archive path: {name}")
            if entry.is_dir():
                directories.add("/".join(parts[1:]))
                continue
            member = "/".join(parts[1:])
            require(member and member not in result, f"Duplicate file: {name}")
            result[member] = archive.read(entry)
    require(len({n.casefold() for n in result}) == len(result), "Case-colliding paths")
    parents = {str(parent) for name in result for parent in PurePosixPath(name).parents}
    require(directories <= (parents | {""}), f"Unexpected empty directory in {path.name}")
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


def verify_dll(data):
    """Read exports and normal/delay-load import names from the shipped AMD64 DLL."""
    def number(fmt, offset):
        return struct.unpack_from("<" + fmt, data, offset)[0]

    nt = number("I", 0x3c)
    require(data[:2] == b"MZ" and data[nt:nt + 4] == b"PE\0\0" and
            number("H", nt + 4) == 0x8664 and number("H", nt + 22) & 0x2000, "Expected AMD64 DLL")
    opt = nt + 24
    require(number("H", opt) == 0x20b and number("I", opt + 108) >= 14, "Invalid PE32+ header")
    table = opt + number("H", nt + 20)
    sections = [struct.unpack_from("<III", data, table + i * 40 + 12)
                for i in range(number("H", nt + 6))]

    def offset(rva, size=1):
        for base, length, raw in sections:
            if base <= rva and rva + size <= base + length and raw + rva - base + size <= len(data):
                return raw + rva - base
        raise ValueError(f"Unmapped PE address {rva:#x}")

    def name_at(rva):
        start = offset(rva)
        return data[start:data.index(b"\0", start)].decode("ascii")

    export_rva = number("I", opt + 112)
    directory = offset(export_rva, 40)
    count = number("I", directory + 24)
    names = offset(number("I", directory + 32), count * 4)
    exports = {name_at(number("I", names + i * 4)) for i in range(count)}
    require(exports == EXPORTS, f"Unexpected DLL exports: {sorted(exports)}")

    imports = set()
    for index, stride, name_field in ((1, 20, 12), (13, 32, 4)):
        rva, size = struct.unpack_from("<II", data, opt + 112 + index * 8)
        if not rva:
            continue
        for relative in range(0, size - stride + 1, stride):
            entry = offset(rva + relative, stride)
            if not any(data[entry:entry + stride]):
                break
            name = number("I", entry + name_field)
            if index == 13 and not number("I", entry) & 1:
                name -= number("Q", opt + 24)  # Older delay descriptors use a VA.
            imports.add(name_at(name).lower())
        else:
            raise ValueError("Unterminated DLL import directory")
    crt = ("vcruntime", "msvcp", "msvcr", "ucrtbase", "concrt", "vccorlib",
           "api-ms-win-crt-", "ext-ms-win-crt-")
    require(imports and "kernel32.dll" in imports, "Missing Windows imports")
    unexpected = sorted(name for name in imports if name.startswith(crt))
    require(not unexpected, f"Dynamic CRT imported: {unexpected}")


def verify(dist):
    version = tomllib.loads((ROOT / "Cargo.toml").read_text("utf-8"))["package"]["version"]
    prefix = f"{MOD}-v{version}"
    runtime = files(dist / f"{prefix}-win64.zip", MOD)
    source_name = f"{prefix}-source.zip"
    source = files(dist / source_name, f"{prefix}-source")
    dll = f"natives/{MOD}.dll"
    expected = set(PLAYER_FILES) | {dll, "docs/BUILD_INFO.json"}
    require(runtime.keys() == expected, f"Unexpected player files: {runtime.keys() ^ expected}")
    for member, origin in PLAYER_FILES.items():
        require(runtime[member] == source[origin], f"Player/source copy mismatch: {member}")
    verify_dll(runtime[dll])
    info = json.loads(runtime["docs/BUILD_INFO.json"])
    require(info["version"] == version and info["source_tag"] == f"v{version}" and
            info["target"] == "x86_64-pc-windows-msvc" and info["source_archive"] == source_name, "Inconsistent build information")
    profile = tomllib.loads(runtime[MOD + ".me3"].decode("utf-8-sig"))
    native, = profile["natives"]
    require(profile["start_online"] is False and native["load_early"] is True and
            native["initializer"]["function"] == INITIALIZER, "Invalid ME3 profile")
    require(native["path"] == dll and native["enabled"] is True and native["optional"] is False,
            "Invalid native path or flags")
    require(info["dll"]["bytes"] == len(runtime[dll]) and
            info["dll"]["sha256"].lower() == hashlib.sha256(runtime[dll]).hexdigest(),
            "DLL differs from build information")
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
