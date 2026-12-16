"""Prepare Psyda's original samples only when the user asks to hear them."""
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import zipfile

REVISION = "ce5255759ae5ec0d1cc859444c0405b8d3ce33ae"
URL = f"https://codeload.github.com/Psyda/CeramicKeys/zip/{REVISION}"
GROUPS = {
    "key": [f"key{i:02}.mp3" for i in range(1, 12)],
    "space": [f"space{i:02}.mp3" for i in range(1, 4)],
    "enter": [f"enter{i:02}.mp3" for i in range(1, 4)]
    + [f"backspace{i:02}.mp3" for i in range(1, 6)],
}
FILES = [name for group in GROUPS.values() for name in group]
DIGEST = "aa5ffae7258ed6b56ad0091813db22eff51cb9927e2fea7c9b9ff487046168bf"
MAX_SAMPLE = 16384


def check(samples):
    digest = hashlib.sha256()
    for name in FILES:
        value = samples[name]
        if not 0 < len(value) <= MAX_SAMPLE:
            raise ValueError("invalid sample size")
        digest.update(name.encode() + b"\0" + len(value).to_bytes(4, "big") + value)
    if digest.hexdigest() != DIGEST:
        raise ValueError("original recordings did not match")
    return samples


def download():
    data = subprocess.check_output([
        "curl", "-q", "--proto", "=https", "--fail", "--silent", "--show-error",
        "--max-filesize", "2097152", "--max-time", "15", URL,
    ], timeout=17)
    samples = {}
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        for name in FILES:
            path = f"CeramicKeys-{REVISION}/keyboardsounds/{name}"
            with archive.open(path) as stream:
                samples[name] = stream.read(MAX_SAMPLE + 1)
    return check(samples)


def cached(folder):
    samples = {}
    for name in FILES:
        path = folder / name
        if path.is_symlink() or not path.is_file():
            return False
        with path.open("rb") as stream:
            samples[name] = stream.read(MAX_SAMPLE + 1)
    try:
        check(samples)
    except ValueError:
        return False
    return True


def prepare():
    cache = Path(os.getenv("XDG_CACHE_HOME") or Path.home() / ".cache")
    folder = cache / "ceramickeys" / REVISION
    if not cached(folder):
        samples = download()
        folder.mkdir(mode=0o700, parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=folder) as temp:
            for name, data in samples.items():
                path = Path(temp) / name
                path.write_bytes(data)
                path.replace(folder / name)
    return {key: [str(folder / name) for name in names] for key, names in GROUPS.items()}


if __name__ == "__main__":
    try:
        print(json.dumps(prepare()))
    except (OSError, ValueError, KeyError, zipfile.BadZipFile, subprocess.SubprocessError) as error:
        print(f"Ceramic Keys could not load the original sounds. {error}", file=sys.stderr)
        sys.exit(1)
