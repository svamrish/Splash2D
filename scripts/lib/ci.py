"""Cross-platform local GitHub Actions CI simulation via 'act' and Docker."""

from __future__ import annotations

import os
import subprocess
import time
from pathlib import Path

from .common import (
    IS_MACOS,
    IS_WINDOWS,
    REPO_ROOT,
    SCRIPTS_DIR,
    Color,
    banner,
    find_executable,
    get_cargo_env,
    log,
    run_cmd,
)

VALID_JOBS: tuple[str, ...] = (
    "splash-2d",
    "plugins",
    "runtime-extensions",
    "native",
    "wasm-and-web",
    "changes",
    "all",
)

JOB_ALIASES: dict[str, str] = {
    "runtime-extensions": "plugins",
    "native": "splash-2d",
    "wasm-and-web": "splash-2d",
}


def _act_install_hint() -> str:
    if IS_WINDOWS:
        return "winget install nektos.act   (or: scoop install act)"
    if IS_MACOS:
        return "brew install act"
    return "curl -s https://raw.githubusercontent.com/nektos/act/master/install.sh | sudo bash"


def _docker_install_hint() -> str:
    if IS_WINDOWS or IS_MACOS:
        return "https://www.docker.com/products/docker-desktop/"
    return "https://docs.docker.com/engine/install/"


def _docker_ps_ok(env: dict[str, str]) -> bool:
    res = run_cmd(["docker", "ps"], env=env, capture=True, check=False)
    return res.returncode == 0


def _ensure_docker_daemon(env: dict[str, str]) -> dict[str, str]:
    """Verify Docker daemon is reachable across Windows, macOS, and Linux."""
    if _docker_ps_ok(env):
        return env

    if IS_WINDOWS:
        for pipe in (
            "npipe:////./pipe/dockerDesktopLinuxEngine",
            "npipe:////./pipe/docker_engine",
        ):
            candidate = dict(env, DOCKER_HOST=pipe)
            if _docker_ps_ok(candidate):
                return candidate

        docker_desktop = Path(r"C:\Program Files\Docker\Docker\Docker Desktop.exe")
        if docker_desktop.is_file():
            log("    Docker daemon is not responding. Launching Docker Desktop...", Color.YELLOW)
            subprocess.Popen([str(docker_desktop)], close_fds=True)
            log("    Waiting up to 60s for Docker daemon to become ready...", Color.YELLOW)
            candidate = dict(env, DOCKER_HOST="npipe:////./pipe/dockerDesktopLinuxEngine")
            for elapsed in range(3, 63, 3):
                time.sleep(3)
                if _docker_ps_ok(candidate):
                    return candidate
                log(f"    Still waiting for engine ({elapsed}/60s)...", Color.GRAY)

    raise RuntimeError(
        "Docker daemon is not running or unreachable.\n"
        "Please start Docker (Docker Desktop / OrbStack / Colima / dockerd) and retry."
    )


def _normalize_shell_scripts() -> None:
    """Ensure any .sh files under scripts/ use Unix LF line endings."""
    if not SCRIPTS_DIR.is_dir():
        return
    for sh_file in SCRIPTS_DIR.glob("*.sh"):
        raw = sh_file.read_bytes()
        if b"\r" in raw:
            normalized = raw.replace(b"\r\n", b"\n").replace(b"\r", b"\n")
            sh_file.write_bytes(normalized)
            log(f"    [Fixed] Normalized {sh_file.name} (CRLF -> LF)", Color.CYAN)


def run_local_ci(
    *,
    job: str = "splash-2d",
    dry_run: bool = False,
    verbose: bool = False,
) -> None:
    """Run .github/workflows/rust.yml locally via 'act' inside Docker."""
    resolved_job = JOB_ALIASES.get(job, job)
    env = get_cargo_env()

    banner("Splash Engine: GitHub Actions Local Simulation")

    log("\n[*] [1/5] Checking 'act' installation...", Color.YELLOW)
    act_path = find_executable("act", env=env)
    if not act_path:
        raise RuntimeError(
            f"'act' is not installed or not on PATH.\nInstall: {_act_install_hint()}"
        )
    log(f"    [+] Found act at: {act_path}", Color.GREEN)

    log("\n[*] [2/5] Checking Docker CLI...", Color.YELLOW)
    docker_path = find_executable("docker", env=env)
    if not docker_path:
        raise RuntimeError(
            f"Docker CLI is not installed or not on PATH.\nInstall: {_docker_install_hint()}"
        )
    log(f"    [+] Found Docker CLI at: {docker_path}", Color.GREEN)

    log("\n[*] [3/5] Verifying Docker daemon...", Color.YELLOW)
    env = _ensure_docker_daemon(env)
    log("    [+] Docker daemon is active and responsive.", Color.GREEN)

    log("\n[*] [4/5] Verifying shell script line endings (LF)...", Color.YELLOW)
    _normalize_shell_scripts()
    log("    [+] Shell scripts verified.", Color.GREEN)

    log("\n[*] [5/5] Launching GitHub Actions simulation with 'act'...", Color.YELLOW)
    artifact_dir = REPO_ROOT / "build" / "artifacts"
    artifact_dir.mkdir(parents=True, exist_ok=True)

    act_args = [
        "act",
        "workflow_dispatch",
        "-P",
        "ubuntu-latest=catthehacker/ubuntu:act-latest",
        "--container-architecture",
        "linux/amd64",
        "--artifact-server-path",
        str(artifact_dir),
    ]
    if resolved_job != "all":
        act_args.extend(["-j", resolved_job])
    if dry_run:
        act_args.append("-n")
        log("    Mode: DRY RUN (Listing steps only)", Color.MAGENTA)
    if verbose:
        act_args.append("-v")

    log(f"    Command: {' '.join(act_args)}\n", Color.GRAY)
    run_cmd(act_args, env=env)

    log("")
    banner("[+] GitHub Actions Local Simulation Passed!", Color.GREEN)
