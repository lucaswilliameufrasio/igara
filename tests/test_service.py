import json
import runpy
import subprocess
import unittest
from pathlib import Path
from unittest.mock import patch

SCRIPT = Path(__file__).resolve().parents[1] / "src/service.py"


class ServiceDeployment(unittest.TestCase):
    def test_new_postgres_uses_loopback_and_stdin_for_unique_credentials(self):
        with (patch("sys.argv", [str(SCRIPT), "postgres", "127.0.0.1"]),
              patch.object(subprocess, "check_output", return_value=""),
              patch.object(subprocess, "run") as run):
            runpy.run_path(str(SCRIPT))
            runpy.run_path(str(SCRIPT))
        first, second = run.call_args_list
        args = first.args[0]
        self.assertIn("127.0.0.1:5432:5432", args)
        self.assertIn("/dev/stdin", args)
        self.assertNotIn(first.kwargs["input"].strip(), args)
        self.assertNotEqual(first.kwargs["input"], second.kwargs["input"])

    def test_existing_service_is_preserved(self):
        for status, address, expected_return in [
            ("running", "127.0.0.1", 0),
            ("exited", "127.0.0.1", 0),
            ("running", "0.0.0.0", "conflict"),
        ]:
            metadata = "\n".join(map(json.dumps, [
                {"org.igara.service": "valkey"}, "valkey/valkey:8",
                {"6379/tcp": [{"HostIp": address, "HostPort": "6379"}]}, status, None]))
            with (self.subTest(status=status, address=address),
                  patch("sys.argv", [str(SCRIPT), "valkey", "127.0.0.1"]),
                  patch.object(subprocess, "check_output", side_effect=["igara-valkey\n", metadata]),
                  patch.object(subprocess, "run") as run,
                  self.assertRaises(SystemExit) as raised):
                runpy.run_path(str(SCRIPT))
            if expected_return == 0:
                self.assertEqual(raised.exception.code, 0)
            else:
                self.assertIn(expected_return, raised.exception.code)
            if status == "exited":
                run.assert_called_once_with(["docker", "start", "igara-valkey"], check=True)
            else:
                run.assert_not_called()
