"""Automated lockstep SemVer calculation, manifest stamping, and pre-publish checks for Splash2D."""

from __future__ import annotations

import json
import re
from pathlib import Path

from .common import REPO_ROOT, Color, banner, log, run_cmd

SEMVER_RE = re.compile(r"^(\d+)\.(\d+)\.(\d+)$")
RELEASE_BRANCH_RE = re.compile(r"^release/(major|minor|patch)/.+$")
VALID_BUMPS = frozenset({"major", "minor", "patch"})
WORKSPACE_PKG_VER_RE = re.compile(
    r'(\[workspace\.package\][\s\S]*?^\s*version\s*=\s*")([^"]+)(")',
    re.MULTILINE,
)
INTERNAL_DEP_RE = re.compile(
    r'^(\s*([A-Za-z0-9_-]+)\s*=\s*\{[^}\n]*path\s*=\s*"[^"]+"[^}\n]*\})',
    re.MULTILINE,
)
DEP_VERSION_RE = re.compile(r'(version\s*=\s*")([^"]+)(")')
BREAKING_SUBJECT_RE = re.compile(r"^[a-z]+(\([^)]+\))?!:", re.IGNORECASE)
FEAT_SUBJECT_RE = re.compile(r"^feat(\([^)]+\))?:", re.IGNORECASE)


def _parse_semver(version: str) -> tuple[int, int, int]:
    match = SEMVER_RE.match(version.strip())
    if not match:
        raise ValueError(f"Invalid SemVer version '{version}' (expected X.Y.Z)")
    return int(match.group(1)), int(match.group(2)), int(match.group(3))


def _discover_package_jsons() -> list[Path]:
    paths: list[Path] = []
    root_pkg = REPO_ROOT / "package.json"
    if root_pkg.is_file():
        paths.append(root_pkg)
    packages_dir = REPO_ROOT / "packages"
    if packages_dir.is_dir():
        for pkg_json in sorted(packages_dir.glob("*/package.json")):
            paths.append(pkg_json)
    return paths


def _read_workspace_version() -> str:
    cargo_toml = (REPO_ROOT / "Cargo.toml").read_text(encoding="utf-8")
    match = WORKSPACE_PKG_VER_RE.search(cargo_toml)
    if not match:
        raise RuntimeError("Could not find [workspace.package] version in Cargo.toml")
    return match.group(2)


def _latest_v_tag() -> str | None:
    """Return the highest successful release tag (vX.Y.Z) sorted numerically by SemVer."""
    res = run_cmd(
        ["git", "tag", "-l", "v*"],
        capture=True,
        check=False,
    )
    if res.returncode != 0:
        return None
    candidates: list[tuple[tuple[int, int, int], str]] = []
    for line in (res.stdout or "").splitlines():
        tag = line.strip()
        if tag.startswith("v") and SEMVER_RE.match(tag[1:]):
            candidates.append((_parse_semver(tag[1:]), tag))
    if not candidates:
        return None
    candidates.sort(key=lambda item: item[0], reverse=True)
    return candidates[0][1]


def parse_bump_from_branch(branch: str) -> str:
    """Extract 'major', 'minor', or 'patch' from a release/{major,minor,patch}/** branch name."""
    normalized = branch.strip().removeprefix("refs/heads/")
    match = RELEASE_BRANCH_RE.match(normalized)
    if not match:
        raise ValueError(
            f"Branch '{branch}' does not match required release branch pattern "
            "'release/major/**', 'release/minor/**', or 'release/patch/**'."
        )
    return match.group(1)


def compute_next_version(
    *,
    bump: str | None = None,
    branch: str | None = None,
    override: str | None = None,
) -> str:
    """Compute the next lockstep SemVer version from a release branch, explicit bump, or commits."""
    if override:
        _parse_semver(override)
        return override.strip()

    resolved_bump = bump.strip().lower() if bump else None
    if branch:
        resolved_bump = parse_bump_from_branch(branch)

    if resolved_bump is not None and resolved_bump not in VALID_BUMPS:
        raise ValueError(f"Invalid bump '{resolved_bump}' (expected one of: major, minor, patch)")

    manifest_ver = _read_workspace_version()
    manifest_tuple = _parse_semver(manifest_ver)

    latest_tag = _latest_v_tag()
    base_tuple = _parse_semver(latest_tag[1:]) if latest_tag else manifest_tuple

    # Explicit release branch (release/{major,minor,patch}/**) or --bump always increments deterministically.
    if resolved_bump is not None:
        major, minor, patch = base_tuple
        if resolved_bump == "major":
            return f"{major + 1}.0.0"
        if resolved_bump == "minor":
            return f"{major}.{minor + 1}.0"
        return f"{major}.{minor}.{patch + 1}"

    # Fallback when called without --branch or --bump (e.g., local preview).
    if not latest_tag:
        return manifest_ver

    if manifest_tuple > base_tuple:
        return manifest_ver

    res = run_cmd(
        ["git", "log", f"{latest_tag}..HEAD", "--format=%s%n%b%n---COMMIT---"],
        capture=True,
        check=False,
    )
    raw_log = res.stdout or ""
    commits = [chunk.strip() for chunk in raw_log.split("---COMMIT---") if chunk.strip()]

    inferred = "patch"
    for commit in commits:
        lines = commit.splitlines()
        subject = lines[0].strip() if lines else ""
        if BREAKING_SUBJECT_RE.match(subject) or "BREAKING CHANGE:" in commit:
            inferred = "major"
            break
        if FEAT_SUBJECT_RE.match(subject):
            inferred = "minor"

    major, minor, patch = base_tuple
    if inferred == "major":
        if major == 0:
            return f"0.{minor + 1}.0"
        return f"{major + 1}.0.0"
    if inferred == "minor":
        return f"{major}.{minor + 1}.0"
    return f"{major}.{minor}.{patch + 1}"


def stamp_version(version: str) -> None:
    """Stamp lockstep version across Cargo.toml and all workspace package.json files."""
    _parse_semver(version)

    cargo_path = REPO_ROOT / "Cargo.toml"
    cargo_text = cargo_path.read_text(encoding="utf-8")

    # 1. Update [workspace.package].version
    updated_cargo, count = WORKSPACE_PKG_VER_RE.subn(
        rf"\g<1>{version}\g<3>", cargo_text, count=1
    )
    if count != 1:
        raise RuntimeError("Failed to update [workspace.package].version in Cargo.toml")

    # 2. Update internal path dependencies in [workspace.dependencies]
    def _replace_dep(match: re.Match[str]) -> str:
        line = match.group(1)
        if DEP_VERSION_RE.search(line):
            return DEP_VERSION_RE.sub(rf"\g<1>{version}\g<3>", line, count=1)
        return line.replace("{", f'{{ version = "{version}",', 1)

    updated_cargo = INTERNAL_DEP_RE.sub(_replace_dep, updated_cargo)
    cargo_path.write_text(updated_cargo, encoding="utf-8")

    # 3. Update root package.json and all packages/*/package.json
    for pkg_path in _discover_package_jsons():
        data = json.loads(pkg_path.read_text(encoding="utf-8"))
        data["version"] = version
        pkg_path.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")

    log(f"[release] Stamped version {version} across Cargo.toml and all package.json manifests.", Color.GREEN)


def check_release_manifests() -> None:
    """Verify lockstep version alignment and crates.io dependency readiness."""
    expected = _read_workspace_version()
    _parse_semver(expected)
    errors: list[str] = []

    cargo_text = (REPO_ROOT / "Cargo.toml").read_text(encoding="utf-8")
    for match in INTERNAL_DEP_RE.finditer(cargo_text):
        line = match.group(1)
        dep_name = match.group(2)
        ver_match = DEP_VERSION_RE.search(line)
        if not ver_match:
            errors.append(
                f"Cargo.toml: internal dependency '{dep_name}' is missing a 'version' field (required for cargo publish)."
            )
        elif ver_match.group(2) != expected:
            errors.append(
                f"Cargo.toml: internal dependency '{dep_name}' has version '{ver_match.group(2)}', expected '{expected}'."
            )

    for pkg_path in _discover_package_jsons():
        data = json.loads(pkg_path.read_text(encoding="utf-8"))
        pkg_ver = data.get("version")
        rel = pkg_path.relative_to(REPO_ROOT)
        if pkg_ver != expected:
            errors.append(f"{rel}: version is '{pkg_ver}', expected '{expected}'.")

    if errors:
        for err in errors:
            log(f"  [ERROR] {err}", Color.RED)
        raise RuntimeError(f"Release manifest check failed with {len(errors)} error(s).")

    log(
        f"[release] All Cargo and npm manifests are synchronized at version {expected}.",
        Color.GREEN,
    )


def _discover_unpublishable_crates() -> list[str]:
    """Return workspace crate names marked publish = false."""
    res = run_cmd(["cargo", "metadata", "--no-deps", "--format-version", "1"], capture=True)
    metadata = json.loads(res.stdout)
    unpublishable: list[str] = []
    for pkg in metadata.get("packages", []):
        publish = pkg.get("publish")
        # publish == [] means publish = false
        if publish is not None and len(publish) == 0:
            unpublishable.append(pkg["name"])
    return unpublishable


def run_release_dry_run(*, offline: bool = False) -> None:
    """Validate manifests, package all publishable Rust crates, and dry-run npm publishing."""
    banner("Splash2D Release Dry-Run Validation")
    check_release_manifests()

    excluded = _discover_unpublishable_crates()
    cargo_args = ["cargo", "package", "--workspace", "--no-verify", "--allow-dirty"]
    if offline:
        cargo_args.append("--offline")
    for crate in excluded:
        cargo_args.extend(["--exclude", crate])

    log("[*] Packaging all publishable Cargo workspace crates...", Color.YELLOW)
    run_cmd(cargo_args)

    log("\n[*] Running npm publish dry-run...", Color.YELLOW)
    run_cmd(["pnpm", "run", "publish:dry-run"])

    log("")
    banner("[+] Release dry-run passed for both Cargo and npm!", Color.GREEN)
