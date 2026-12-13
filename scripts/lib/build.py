"""Unified native, WebAssembly, plugin/extension, and frontend package builder for Splash2D."""

from __future__ import annotations

import re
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
_CARGO_NAME_RE = re.compile(r'^\s*name\s*=\s*"([^"]+)"', re.MULTILINE)


def discover_plugin_crates() -> tuple[str, ...]:
    """Auto-discover all Rust plugin crates under crates/plugins/*/Cargo.toml."""
    plugins_dir = REPO_ROOT / "crates" / "plugins"
    if not plugins_dir.is_dir():
        return ()

    crates: list[str] = []
    for cargo_toml in sorted(plugins_dir.glob("*/Cargo.toml")):
        text = cargo_toml.read_text(encoding="utf-8")
        match = _CARGO_NAME_RE.search(text)
        if match:
            crates.append(match.group(1))
    return tuple(crates)


def _require_tool(name: str, install_hint: str) -> None:
    if not find_executable(name):
        raise RuntimeError(
            f"Required tool '{name}' was not found on PATH.\nInstall: {install_hint}"
        )


def run_wasm_build(
    *,
    dev: bool = False,
    if_missing: bool = False,
    include_webgl: bool = True,
) -> None:
    """Build splash2d-web (slim WebGPU+Canvas2D + optional on-demand WebGL variant) and stage plugins."""
    wasm_profile = "--dev" if dev else "--release"
    cargo_subdir = "debug" if dev else "release"

    web_crate_dir = REPO_ROOT / "crates" / "engine-2d" / "web"
    web_pkg_root = REPO_ROOT / "packages" / "web"
    web_dist_dir = web_pkg_root / "dist"
    webgl_dist_dir = web_dist_dir / "webgl"
    web_ext_src_dir = web_pkg_root / "extensions"
    web_ext_dist_dir = web_dist_dir / "extensions"

    slim_ready = (
        (web_dist_dir / "splash_web_bg.wasm").is_file()
        and (web_dist_dir / "splash_web.js").is_file()
    )
    webgl_ready = (
        not include_webgl
        or (
            (webgl_dist_dir / "splash_web_webgl_bg.wasm").is_file()
            and (webgl_dist_dir / "splash_web_webgl.js").is_file()
        )
    )

    if if_missing and slim_ready and webgl_ready:
        log(
            "[@splash2d/web] Existing WASM build found in packages/web/dist/, skipping rebuild.",
            Color.GRAY,
        )
        return

    _require_tool("wasm-pack", "https://rustwasm.github.io/wasm-pack/installer/")
    _require_tool("cargo", "https://rustup.rs/")

    log(
        f"[@splash2d/web] Building Splash2D WebAssembly (WebGPU + Canvas2D, {'dev' if dev else 'release'})...",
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

    if include_webgl:
        log(
            f"[@splash2d/web] Building on-demand WebGL WebAssembly variant ({'dev' if dev else 'release'})...",
            Color.CYAN,
        )
        webgl_dist_dir.mkdir(parents=True, exist_ok=True)
        run_cmd(
            [
                "wasm-pack",
                "build",
                str(web_crate_dir),
                "--target",
                "web",
                "--out-dir",
                str(webgl_dist_dir),
                "--out-name",
                "splash_web_webgl",
                wasm_profile,
                "--",
                "--features",
                "webgl",
            ]
        )
        for generated in ("package.json", ".gitignore"):
            generated_path = webgl_dist_dir / generated
            if generated_path.exists():
                generated_path.unlink()

    plugin_crates = discover_plugin_crates()
    if plugin_crates:
        log(
            f"[@splash2d/web] Compiling plugin crates for wasm32-unknown-unknown: {', '.join(plugin_crates)}...",
            Color.CYAN,
        )
        cargo_args = ["build"]
        for crate in plugin_crates:
            cargo_args.extend(["-p", crate])
        cargo_args.extend(["--target", "wasm32-unknown-unknown"])
        if not dev:
            cargo_args.append("--release")

        run_cmd(["cargo", *cargo_args])

        log("[@splash2d/web] Staging plugin WASM binaries and JS shims...", Color.GRAY)
        web_ext_dist_dir.mkdir(parents=True, exist_ok=True)

        plugin_stems = {crate.replace("-", "_") for crate in plugin_crates}
        wasm_target_dir = get_cargo_target_dir() / "wasm32-unknown-unknown" / cargo_subdir
        if wasm_target_dir.is_dir():
            for entry in wasm_target_dir.iterdir():
                if (
                    entry.is_file()
                    and entry.suffix == ".wasm"
                    and entry.stem in plugin_stems
                ):
                    shutil.copy2(entry, web_ext_dist_dir / entry.name)

        if web_ext_src_dir.is_dir():
            for entry in web_ext_src_dir.iterdir():
                if entry.is_file() and entry.suffix == ".js":
                    shutil.copy2(entry, web_ext_dist_dir / entry.name)

    log(
        "[@splash2d/web] Built packages/web/dist/ and staged plugins successfully.",
        Color.GREEN,
    )


def run_full_build(
    *,
    dev: bool = False,
    skip_native: bool = False,
    skip_web: bool = False,
    out_dir: str = "build",
) -> None:
    """Build native libraries, WASM package, plugins, and frontend SDKs into a staged build/ tree."""
    banner("Splash2D Engine: Full Local Build & Staging Pipeline")

    profile = "debug" if dev else "release"
    dist_path = Path(out_dir)
    if not dist_path.is_absolute():
        dist_path = REPO_ROOT / dist_path

    native_lib_dir = dist_path / "libraries"
    native_ext_dir = dist_path / "extensions" / "native"
    web_pkg_dir = dist_path / "splash2d" / "wasm"
    web_ext_dir = dist_path / "extensions" / "web"
    charts_lib_dir = dist_path / "charts-lib"

    for directory in (
        native_lib_dir,
        native_ext_dir,
        web_pkg_dir,
        web_ext_dir,
        charts_lib_dir,
    ):
        directory.mkdir(parents=True, exist_ok=True)

    plugin_crates = discover_plugin_crates()
    plugin_stems = {crate.replace("-", "_") for crate in plugin_crates}

    # 1. Native Build (Core Libraries & Plugin Dynamic Libraries)
    if not skip_native:
        _require_tool("cargo", "https://rustup.rs/")
        log(f"\n[*] [1/3] Building Native Workspace ({profile})...", Color.YELLOW)
        cargo_args = ["cargo", "build", "--workspace"]
        if not dev:
            cargo_args.append("--release")
        run_cmd(cargo_args)

        target_dir = get_cargo_target_dir() / profile
        log("[*] Staging native libraries and plugins...", Color.GRAY)
        if target_dir.is_dir():
            for entry in target_dir.iterdir():
                if (
                    entry.is_file()
                    and entry.suffix.lower() in NATIVE_LIB_EXTENSIONS
                    and "splash" in entry.stem.lower()
                ):
                    shutil.copy2(entry, native_lib_dir / entry.name)
                    normalized_stem = entry.stem.removeprefix("lib")
                    if normalized_stem in plugin_stems:
                        shutil.copy2(entry, native_ext_dir / entry.name)

    # 2. WebAssembly & Frontend Packages
    if not skip_web:
        log("\n[*] [2/3] Building WebAssembly Package & Plugins...", Color.YELLOW)
        run_wasm_build(dev=dev, if_missing=False)

        log("[*] Staging WebAssembly core package and web plugins...", Color.GRAY)
        web_dist = REPO_ROOT / "packages" / "web" / "dist"
        copy_tree_contents(web_dist, web_pkg_dir)
        if (web_dist / "extensions").is_dir():
            copy_tree_contents(web_dist / "extensions", web_ext_dir)

        _require_tool("pnpm", "https://pnpm.io/installation")
        log(
            "\n[*] [3/3] Building Frontend Packages (@splash2d/web & plugin SDKs)...",
            Color.YELLOW,
        )
        run_cmd(["pnpm", "run", "build:packages"])

        charts_dist = REPO_ROOT / "packages" / "charts" / "dist"
        if charts_dist.is_dir():
            log("[*] Staging Charts plugin SDK...", Color.GRAY)
            copy_tree_contents(charts_dist, charts_lib_dir)

    log("")
    banner("[+] All Splash2D Libraries & Plugins Built & Staged Successfully!", Color.GREEN)
    log(f" Artifacts staged in '{dist_path}':", Color.CYAN)
    log(f"   - Native Libraries:   {native_lib_dir}")
    log(f"   - Native Plugins:     {native_ext_dir}")
    log(f"   - WASM Core Package:  {web_pkg_dir}")
    log(f"   - Web Plugins:        {web_ext_dir}")
    log(f"   - Charts Plugin SDK:  {charts_lib_dir}")
    log("=" * 53, Color.CYAN)
