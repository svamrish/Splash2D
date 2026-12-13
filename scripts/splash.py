#!/usr/bin/env python3
"""Unified cross-platform CLI for building, auditing, and testing Splash."""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

# Ensure scripts/ is on sys.path regardless of working directory
_SCRIPTS_DIR = Path(__file__).resolve().parent
if str(_SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(_SCRIPTS_DIR))

from lib.build import run_full_build, run_wasm_build
from lib.ci import VALID_JOBS, run_local_ci
from lib.common import Color, log
from lib.health import run_health_check
from lib.release import (
    check_release_manifests,
    compute_next_version,
    run_release_dry_run,
    stamp_version,
)


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="splash.py",
        description="Cross-platform build, WebAssembly, health audit, and local CI CLI for Splash.",
    )
    sub = parser.add_subparsers(dest="command", required=True)

    # build
    p_build = sub.add_parser(
        "build",
        help="Build native libraries, WASM package, extensions, and frontend SDKs into build/.",
    )
    p_build.add_argument("--dev", action="store_true", help="Build debug/development profile instead of release.")
    p_build.add_argument("--skip-native", action="store_true", help="Skip native Rust workspace build.")
    p_build.add_argument("--skip-web", action="store_true", help="Skip WASM and frontend package builds.")
    p_build.add_argument("--out-dir", default="build", help="Destination staging directory (default: build).")

    # wasm
    p_wasm = sub.add_parser(
        "wasm",
        help="Build splash2d-web via wasm-pack and stage WASM runtime extensions.",
    )
    p_wasm.add_argument("--dev", action="store_true", help="Build with debug symbols.")
    p_wasm.add_argument(
        "--if-missing",
        action="store_true",
        help="Skip rebuild if packages/web/dist/ already contains compiled WASM artifacts.",
    )
    p_wasm.add_argument(
        "--no-webgl",
        action="store_true",
        help="Skip building the optional on-demand WebGL WASM variant.",
    )

    # health
    p_health = sub.add_parser(
        "health",
        help="Run security audit, clippy, coverage, tech debt, rustfmt, and unused dependency checks.",
    )
    p_health.add_argument("--security-only", action="store_true", help="Run only cargo audit.")
    p_health.add_argument("--clippy-only", action="store_true", help="Run only cargo clippy.")
    p_health.add_argument("--coverage-only", action="store_true", help="Run only cargo llvm-cov.")
    p_health.add_argument("--tech-debt-only", action="store_true", help="Run only tech debt scanner.")
    p_health.add_argument("--skip-coverage", action="store_true", help="Skip coverage analysis for faster runs.")
    p_health.add_argument("--no-open", action="store_true", help="Do not open the HTML report in a browser.")
    p_health.add_argument(
        "--no-install",
        action="store_true",
        help="Do not auto-install missing cargo tools or rustup components.",
    )
    p_health.add_argument("--output-dir", default="reports", help="Output report directory (default: reports).")
    p_health.add_argument("--json", action="store_true", help="Also emit reports/health_report.json.")

    # ci
    p_ci = sub.add_parser(
        "ci",
        help="Simulate .github/workflows/rust.yml locally using 'act' and Docker.",
    )
    p_ci.add_argument(
        "--job",
        default="splash-2d",
        choices=VALID_JOBS,
        help="CI job to simulate (default: splash-2d).",
    )
    p_ci.add_argument("--dry-run", action="store_true", help="Validate workflow steps without running containers.")
    p_ci.add_argument("--verbose", action="store_true", help="Enable verbose act logging (-v).")

    # release
    p_rel = sub.add_parser(
        "release",
        help="Check manifests, compute SemVer, stamp versions, or run publish dry-runs.",
    )
    rel_sub = p_rel.add_subparsers(dest="release_action", required=True)
    rel_sub.add_parser("check", help="Verify lockstep version alignment across Cargo and npm manifests.")
    p_next = rel_sub.add_parser("next-version", help="Print the next SemVer version for release.")
    p_next.add_argument(
        "--bump",
        choices=("major", "minor", "patch"),
        default=None,
        help="Explicit SemVer bump type (major, minor, or patch).",
    )
    p_next.add_argument(
        "--branch",
        default=None,
        help="Source release branch name (release/{major,minor,patch}/**).",
    )
    p_next.add_argument("--override", default=None, help="Explicit X.Y.Z version override.")
    p_stamp = rel_sub.add_parser("stamp", help="Stamp X.Y.Z across Cargo.toml and package.json files.")
    p_stamp.add_argument("version", help="SemVer version to stamp (e.g., 0.2.0).")
    p_dry = rel_sub.add_parser("dry-run", help="Run manifest check, cargo package, and pnpm publish --dry-run.")
    p_dry.add_argument("--offline", action="store_true", help="Pass --offline to cargo package.")

    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)

    try:
        if args.command == "build":
            run_full_build(
                dev=args.dev,
                skip_native=args.skip_native,
                skip_web=args.skip_web,
                out_dir=args.out_dir,
            )
        elif args.command == "wasm":
            run_wasm_build(
                dev=args.dev,
                if_missing=args.if_missing,
                include_webgl=not args.no_webgl,
            )
        elif args.command == "health":
            run_health_check(
                security_only=args.security_only,
                clippy_only=args.clippy_only,
                coverage_only=args.coverage_only,
                tech_debt_only=args.tech_debt_only,
                skip_coverage=args.skip_coverage,
                no_open=args.no_open,
                no_install=args.no_install,
                output_dir=args.output_dir,
                emit_json=args.json,
            )
        elif args.command == "ci":
            run_local_ci(
                job=args.job,
                dry_run=args.dry_run,
                verbose=args.verbose,
            )
        elif args.command == "release":
            if args.release_action == "check":
                check_release_manifests()
            elif args.release_action == "next-version":
                print(
                    compute_next_version(
                        bump=args.bump,
                        branch=args.branch,
                        override=args.override,
                    )
                )
            elif args.release_action == "stamp":
                stamp_version(args.version)
            elif args.release_action == "dry-run":
                run_release_dry_run(offline=args.offline)
        else:
            parser.error(f"Unknown command: {args.command}")
        return 0
    except KeyboardInterrupt:
        log("\n[!] Interrupted by user.", Color.YELLOW)
        return 130
    except Exception as exc:
        log(f"\n[ERROR] {exc}", Color.RED)
        return 1


if __name__ == "__main__":
    sys.exit(main())
