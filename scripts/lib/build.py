"""Unified native, WebAssembly, and frontend package builder for Splash2D."""

from __future__ import annotations

import shutil
from pathlib import Path

from .common import (
    REPO_ROOT,
    Color,
    banner,
    copy_tree_contents,
    find_executable,
    get_cargo_target_dir,
    log,
    run_cmd,
)

NATIVE_LIB_EXTENSIONS: frozenset[str] = frozenset({".dll", ".so", ".dylib", ".lib"})


def _require_tool(name: str, install_hint: str) -> None:
    if not find_executable(name):
        raise RuntimeError(
            f"Required tool '{name}' was not found on PATH.\nInstall: {install_hint}"
        )


def run_wasm_build(*, dev: bool = False, if_missing: bool = False) -> None:
    """Build splash2d-web via wasm-pack into packages/web/dist/."""
    wasm_profile = "--dev" if dev else "--release"

    web_crate_dir = REPO_ROOT / "crates" / "engine-2d" / "web"
    web_pkg_root = REPO_ROOT / "packages" / "web"
    web_dist_dir = web_pkg_root / "dist"

    if (
        if_missing
        and (web_dist_dir / "splash_web_bg.wasm").is_file()
        and (web_dist_dir / "splash_web.js").is_file()
    ):
        log(
            "[@splash2d/web] Existing WASM build found in packages/web/dist/, skipping rebuild.",
            Color.GRAY,
        )
        return

    _require_tool("wasm-pack", "https://rustwasm.github.io/wasm-pack/installer/")
    _require_tool("cargo", "https://rustup.rs/")

    log(
        f"[@splash2d/web] Building Splash2D WebAssembly ({'dev' if dev else 'release'})...",
        Color.CYAN,
    )
    web_dist_dir.mkdir(parents=True, exist_ok=True)

    run_cmd(
        [
            "wasm-pack",
            "build",
            str(web_crate_dir),
            "--target",
            "web",
            "--out-dir",
            str(web_dist_dir),
            "--out-name",
            "splash_web",
            wasm_profile,
        ]
    )

    # Remove wasm-pack generated package.json / .gitignore so packages/web/package.json
    # remains the single source of truth.
    for generated in ("package.json", ".gitignore"):
        generated_path = web_dist_dir / generated
        if generated_path.exists():
            generated_path.unlink()

    log(
        "[@splash2d/web] Built packages/web/dist/ successfully.",
        Color.GREEN,
    )


def run_full_build(
    *,
    dev: bool = False,
    skip_native: bool = False,
    skip_web: bool = False,
    out_dir: str = "build",
) -> None:
    """Build native libraries, WASM package, and frontend SDKs into a staged build/ tree."""
    banner("Splash2D Engine: Full Local Build & Staging Pipeline")

    profile = "debug" if dev else "release"
    dist_path = Path(out_dir)
    if not dist_path.is_absolute():
        dist_path = REPO_ROOT / dist_path

    native_lib_dir = dist_path / "libraries"
    web_pkg_dir = dist_path / "splash2d" / "wasm"
    charts_lib_dir = dist_path / "charts-lib"

    for directory in (
        native_lib_dir,
        web_pkg_dir,
        charts_lib_dir,
    ):
        directory.mkdir(parents=True, exist_ok=True)

    # 1. Native Build (Shared Libraries)
    if not skip_native:
        _require_tool("cargo", "https://rustup.rs/")
        log(f"\n[*] [1/3] Building Native Workspace ({profile})...", Color.YELLOW)
        cargo_args = ["cargo", "build", "--workspace"]
        if not dev:
            cargo_args.append("--release")
        run_cmd(cargo_args)

        target_dir = get_cargo_target_dir() / profile
        log("[*] Staging native shared libraries...", Color.GRAY)
        if target_dir.is_dir():
            for entry in target_dir.iterdir():
                if (
                    entry.is_file()
                    and entry.suffix.lower() in NATIVE_LIB_EXTENSIONS
                    and "splash" in entry.stem.lower()
                ):
                    shutil.copy2(entry, native_lib_dir / entry.name)

    # 2. WebAssembly & Frontend Packages
    if not skip_web:
        log("\n[*] [2/3] Building WebAssembly Package...", Color.YELLOW)
        run_wasm_build(dev=dev, if_missing=False)

        log("[*] Staging WebAssembly core package...", Color.GRAY)
        web_dist = REPO_ROOT / "packages" / "web" / "dist"
        copy_tree_contents(web_dist, web_pkg_dir)

        _require_tool("pnpm", "https://pnpm.io/installation")
        log(
            "\n[*] [3/3] Building Frontend Packages (@splash2d/web & @splash2d/charts)...",
            Color.YELLOW,
        )
        run_cmd(["pnpm", "run", "build:packages"])

        log("[*] Staging Charts library...", Color.GRAY)
        copy_tree_contents(REPO_ROOT / "packages" / "charts" / "dist", charts_lib_dir)

    log("")
    banner("[+] All Splash2D Libraries Built & Staged Successfully!", Color.GREEN)
    log(f" Artifacts staged in '{dist_path}':", Color.CYAN)
    log(f"   - Native Libraries:   {native_lib_dir}")
    log(f"   - WASM Core Package:  {web_pkg_dir}")
    log(f"   - Charts Build:       {charts_lib_dir}")
    log("=" * 53, Color.CYAN)
