import secrets
import json
import subprocess
import sys

service, address = sys.argv[1:]
name = "igara-" + service
port, image = {
    "postgres": ("5432", "postgres:17"),
    "valkey": ("6379", "valkey/valkey:8"),
}[service]
label = "org.igara.service"
existing = subprocess.check_output(["docker", "container", "ls", "-a", "--format", "{{.Names}}",
                                    "--filter", f"name=^/{name}$"], text=True).splitlines()
if name in existing:
    fields = ["Config.Labels", "Config.Image", "HostConfig.PortBindings", "State.Status"]
    template = "\n".join("{{json ." + field + "}}" for field in fields)
    template += '\n{{if .State.Health}}{{json .State.Health.Status}}{{else}}null{{end}}'
    metadata = subprocess.check_output(["docker", "container", "inspect", "--format", template, name], text=True)
    labels, current_image, bindings, status, health = map(json.loads, metadata.splitlines())
    expected = [{"HostIp": address, "HostPort": port}]
    if ((labels or {}).get(label) != service or current_image != image
            or bindings != {port + "/tcp": expected}):
        sys.exit(f"{name} conflicts with requested configuration; left unchanged")
    if status in ("created", "exited"):
        subprocess.run(["docker", "start", name], check=True)
    elif status != "running" or health == "unhealthy":
        sys.exit(f"{name} needs inspection; left unchanged")
    sys.exit(0)
args = ["docker", "run", "-d", "--name", name, "--label", f"{label}={service}",
        "-p", f"{address}:{port}:{port}"]
environment = None
if service == "postgres":
    args.extend(["--env-file", "/dev/stdin"])
    environment = "POSTGRES_PASSWORD=" + secrets.token_urlsafe(32) + "\n"
subprocess.run([*args, image], input=environment, text=True, check=True)
