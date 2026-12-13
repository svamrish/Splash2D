"""Shared cross-platform utilities for Splash CLI scripts."""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
import webbrowser
from pathlib import Path
from typing import Mapping, Sequence

SCRIPTS_DIR: Path = Path(__file__).resolve().parent.parent
REPO_ROOT: Path = SCRIPTS_DIR.parent
IS_WINDOWS: bool = sys.platform == "win32"
IS_MACOS: bool = sys.platform == "darwin"
IS_LINUX: bool = sys.platform.startswith("linux")


def _enable_windows_ansi() -> None:
    """Enable ANSI VT100 escape sequences on Windows consoles when available."""
    if not IS_WINDOWS:
        return
    try:
        import ctypes

        kernel32 = ctypes.windll.kernel32  # type: ignore[attr-defined]
        handle = kernel32.GetStdHandle(-11)  # STD_OUTPUT_HANDLE
        mode = ctypes.c_uint32()
        if kernel32.GetConsoleMode(handle, ctypes.byref(mode)):
            kernel32.SetConsoleMode(handle, mode.value | 0x0004)
    except Exception:
        pass


_enable_windows_ansi()


def _colors_enabled() -> bool:
    if os.environ.get("NO_COLOR"):
        return False
    if os.environ.get("FORCE_COLOR"):
        return True
    try:
        return sys.stdout.isatty()
    except Exception:
        return False


class Color:
    """Lightweight ANSI color helper respecting NO_COLOR and TTY detection."""

    RESET = "\033[0m"
    CYAN = "\033[36m"
    YELLOW = "\033[33m"
    GREEN = "\033[32m"
    RED = "\033[31m"
    MAGENTA = "\033[35m"
    BLUE = "\033[34m"
    GRAY = "\033[90m"
    WHITE = "\033[97m"

    @classmethod
    def wrap(cls, text: str, code: str) -> str:
        if not _colors_enabled():
            return text
        return f"{code}{text}{cls.RESET}"


def log(message: str, color: str = "") -> None:
    """Print a message with optional ANSI color, safely handling Windows encodings."""
    text = Color.wrap(message, color) if color else message
    try:
        print(text, flush=True)
    except UnicodeEncodeError:
        encoded = text.encode(sys.stdout.encoding or "utf-8", errors="replace").decode(
            sys.stdout.encoding or "utf-8", errors="replace"
        )
        print(encoded, flush=True)


def banner(title: str, color: str = Color.CYAN) -> None:
    line = "=" * 53
    log(line, color)
    log(f" {title}", color)
    log(line, color)


def get_cargo_env(extra: Mapping[str, str] | None = None) -> dict[str, str]:
    """Return a copy of os.environ with ~/.cargo/bin prepended to PATH if needed."""
    env = dict(os.environ)
    cargo_bin = str(Path.home() / ".cargo" / "bin")
    current_path = env.get("PATH", "")
    parts = current_path.split(os.pathsep) if current_path else []
    normalized_target = os.path.normcase(os.path.normpath(cargo_bin))
    already_present = any(
        os.path.normcase(os.path.normpath(p)) == normalized_target for p in parts if p
    )
    if not already_present:
        env["PATH"] = f"{cargo_bin}{os.pathsep}{current_path}" if current_path else cargo_bin
    if extra:
        env.update(extra)
    return env


def get_cargo_target_dir() -> Path:
    """Resolve Cargo target directory, honoring CARGO_TARGET_DIR when set."""
    override = os.environ.get("CARGO_TARGET_DIR")
    if override:
        return Path(override).expanduser().resolve()
    return REPO_ROOT / "target"


def find_executable(name: str, env: Mapping[str, str] | None = None) -> str | None:
    """Locate an executable on PATH (handles .exe/.cmd/.bat on Windows)."""
    search_env = env if env is not None else get_cargo_env()
    return shutil.which(name, path=search_env.get("PATH"))


def run_cmd(
    args: Sequence[str],
    *,
    cwd: Path | None = None,
    env: Mapping[str, str] | None = None,
    capture: bool = False,
    check: bool = True,
) -> subprocess.CompletedProcess[str]:
    """Run an external command safely across Windows, macOS, and Linux."""
    if not args:
        raise ValueError("Command args must not be empty.")

    effective_env = dict(env) if env is not None else get_cargo_env()
    resolved = find_executable(args[0], env=effective_env)
    cmd = [resolved if resolved else args[0], *args[1:]]

    result = subprocess.run(
        cmd,
        cwd=str(cwd or REPO_ROOT),
        env=effective_env,
        text=True,
        encoding="utf-8",
        errors="replace",
        stdout=subprocess.PIPE if capture else None,
        stderr=subprocess.STDOUT if capture else None,
        check=False,
    )
    if check and result.returncode != 0:
        raise RuntimeError(
            f"Command failed (exit code {result.returncode}): {' '.join(args)}"
        )
    return result


def copy_tree_contents(src: Path, dst: Path) -> None:
    """Recursively copy contents of src directory into dst directory."""
    if not src.exists():
        return
    dst.mkdir(parents=True, exist_ok=True)
    shutil.copytree(src, dst, dirs_exist_ok=True)


def is_headless() -> bool:
    """Return True when running in CI or a headless Linux environment."""
    if os.environ.get("CI"):
        return True
    if IS_LINUX and not os.environ.get("DISPLAY") and not os.environ.get("WAYLAND_DISPLAY"):
        return True
    return False


def open_in_browser(file_path: Path) -> bool:
    """Open a local file in the default browser unless headless."""
    if is_headless():
        return False
    try:
        return webbrowser.open(file_path.resolve().as_uri())
    except Exception:
        return False
