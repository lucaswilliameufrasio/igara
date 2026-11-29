import json
import os
import shutil
import subprocess

docker = shutil.which("docker")
status = "absent"
if docker:
    try:
        probe = subprocess.run(
            [docker, "info", "--format", "{{.ServerVersion}}"],
            stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, timeout=3,
            env={**os.environ, "LC_ALL": "C"},
        )
        if probe.returncode == 0:
            status = "ready"
        elif b"permission denied" in probe.stderr.lower():
            status = "permission"
        else:
            status = "unreachable"
    except subprocess.TimeoutExpired:
        status = "timeout"
print(json.dumps(dict(tar=bool(shutil.which("tar")), docker=bool(docker),
                      docker_status=status, supervision=hasattr(os, "WNOWAIT") and hasattr(os, "killpg"),
                      free_bytes=shutil.disk_usage(os.path.expanduser("~")).free)))
