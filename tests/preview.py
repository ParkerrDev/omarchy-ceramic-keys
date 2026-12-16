"""Exercise the preview cache offline without distributing recordings."""
import hashlib
import io
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import preview


def fixture():
    digest = hashlib.sha256()
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w") as archive:
        for name in preview.FILES:
            value = name.encode()
            digest.update(name.encode() + b"\0" + len(value).to_bytes(4, "big") + value)
            archive.writestr(f"CeramicKeys-{preview.REVISION}/keyboardsounds/{name}", value)
        archive.writestr("../unexpected", b"unrelated")
    return digest.hexdigest(), buffer.getvalue()


class PreviewTests(unittest.TestCase):
    def setUp(self):
        self.cache = self.enterContext(tempfile.TemporaryDirectory())
        self.enterContext(patch.dict(os.environ, XDG_CACHE_HOME=self.cache))
        digest, data = fixture()
        self.enterContext(patch.object(preview, "DIGEST", digest))
        self.fetch = self.enterContext(patch("subprocess.check_output", return_value=data))

    def test_first_play_and_offline_reuse(self):
        groups = preview.prepare()
        self.assertEqual({k: len(v) for k, v in groups.items()}, {"key": 11, "space": 3, "enter": 8})
        files = [path.name for path in Path(self.cache).rglob("*") if path.is_file()]
        self.assertCountEqual(files, preview.FILES)
        self.assertEqual(preview.prepare(), groups)
        self.fetch.assert_called_once()
        self.assertIn(preview.URL, self.fetch.call_args.args[0])

    def test_bad_archive_writes_nothing(self):
        with patch.object(preview, "DIGEST", "incorrect"):
            with self.assertRaises(ValueError):
                preview.prepare()
        self.assertEqual(list(Path(self.cache).iterdir()), [])

    def test_cache_corruption_never_reaches_playback(self):
        first = Path(preview.prepare()["space"][0])
        first.write_bytes(b"changed")
        self.fetch.side_effect = OSError("offline")
        with self.assertRaises(OSError):
            preview.prepare()
        self.fetch.side_effect = None
        preview.prepare()
        self.assertEqual(first.read_bytes(), first.name.encode())

    def test_replacing_link_keeps_its_target(self):
        first = Path(preview.prepare()["key"][0])
        target = Path(self.cache) / "keep"
        target.write_bytes(b"untouched")
        first.unlink()
        first.symlink_to(target)
        preview.prepare()
        self.assertFalse(first.is_symlink())
        self.assertEqual(target.read_bytes(), b"untouched")


if __name__ == "__main__":
    unittest.main()
