import json
import tempfile
import unittest
from pathlib import Path

from src.docker_config import configure


class DockerConfiguration(unittest.TestCase):
    def test_merge_preview_idempotence_and_invalid_input(self):
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "daemon.json"
            original = '{"log-driver":"local","features":{"other":true}}'
            path.write_text(original)
            self.assertTrue(configure(path, False))
            self.assertEqual(path.read_text(), original)
            self.assertTrue(configure(path, True))
            self.assertEqual(json.loads(path.read_text()), {
                "log-driver": "local", "features": {"other": True, "buildkit": True}})
            mtime = path.stat().st_mtime_ns
            self.assertFalse(configure(path, True))
            self.assertEqual(path.stat().st_mtime_ns, mtime)
            path.write_text("{invalid")
            with self.assertRaises(ValueError):
                configure(path, True)
            self.assertEqual(path.read_text(), "{invalid")
