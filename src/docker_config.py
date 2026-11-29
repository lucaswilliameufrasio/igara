import json
import os
import stat
import sys
import tempfile
from pathlib import Path


def configure(path, apply):
    try:
        metadata = path.lstat()
        if not stat.S_ISREG(metadata.st_mode):
            raise ValueError("daemon.json is not a regular file")
        config = json.loads(path.read_text())
    except FileNotFoundError:
        metadata = None
        config = {}
    features = config.setdefault("features", {})
    if features.get("buildkit") is True:
        return False
    features["buildkit"] = True
    if apply:
        path.parent.mkdir(exist_ok=True, parents=True)
        with tempfile.NamedTemporaryFile(dir=path.parent, mode="w", delete=False) as f:
            try:
                json.dump(config, f, indent=2)
                f.write("\n")
                f.flush()
                if metadata:
                    os.fchown(f.fileno(), metadata.st_uid, metadata.st_gid)
                    os.fchmod(f.fileno(), stat.S_IMODE(metadata.st_mode))
                os.fsync(f.fileno())
                os.replace(f.name, path)
            finally:
                Path(f.name).unlink(missing_ok=True)
    return True


if __name__ == "__main__":
    print("change" if configure(Path("/etc/docker/daemon.json"), sys.argv[1] == "apply") else "unchanged")
