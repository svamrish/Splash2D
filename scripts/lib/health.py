"""Cross-platform Health, Quality, Coverage & Security Audit Suite for Splash."""

from __future__ import annotations

import dataclasses
import datetime
import html
import json
import re
from pathlib import Path

from .common import (
    REPO_ROOT,
    Color,
    banner,
    find_executable,
    log,
    open_in_browser,
    run_cmd,
)


@dataclasses.dataclass
class ActionItem:
    priority: str
    priority_order: int
    category: str
    target: str
    title: str
    details: str
    action: str
    url: str = ""


def _ensure_tool(
    command_name: str,
    install_args: list[str],
    description: str,
    *,
    allow_install: bool,
) -> bool:
    if find_executable(command_name):
        return True
    if not allow_install:
        log(
            f"[*] Dependency '{description}' ({command_name}) is not installed (--no-install set; skipping).",
            Color.YELLOW,
        )
        return False

    log(f"[*] Dependency '{description}' ({command_name}) is not installed.", Color.YELLOW)
    log(f"    Installing automatically: {' '.join(install_args)} ...", Color.CYAN)
    res = run_cmd(install_args, check=False)
    if res.returncode == 0 and find_executable(command_name):
        log(f"    [+] Successfully installed {description} ({command_name})!", Color.GREEN)
        return True

    log(
        f"    [!] Failed to install {command_name}. Some checks may be skipped.",
        Color.YELLOW,
    )
    return False


def _ensure_rustup_component(
    component_name: str,
    cargo_subcommand: str,
    *,
    allow_install: bool,
) -> bool:
    res = run_cmd(["cargo", cargo_subcommand, "--version"], capture=True, check=False)
    output = res.stdout or ""
    if res.returncode == 0 and not re.search(
        r"no such command|is not installed|not found", output, re.IGNORECASE
    ):
        return True
    if not allow_install:
        log(
            f"[*] Rustup component '{component_name}' is not installed (--no-install set; skipping).",
            Color.YELLOW,
        )
        return False

    log(f"[*] Rustup component '{component_name}' is not installed.", Color.YELLOW)
    log(f"    Installing automatically: rustup component add {component_name} ...", Color.CYAN)
    install_res = run_cmd(["rustup", "component", "add", component_name], check=False)
    return install_res.returncode == 0


def _run_security_audit(items: list[ActionItem], *, allow_install: bool) -> None:
    log("\n[*] Running Security Audit (cargo audit)...", Color.YELLOW)
    has_audit = _ensure_tool(
        "cargo-audit",
        ["cargo", "install", "cargo-audit"],
        "Cargo Security Auditor",
        allow_install=allow_install,
    )
    if not has_audit:
        items.append(
            ActionItem(
                priority="High",
                priority_order=2,
                category="Security",
                target="Tooling",
                title="cargo-audit is not installed",
                details="Security vulnerability scanning was skipped because cargo-audit is unavailable.",
                action="Run: cargo install cargo-audit manually in your terminal.",
                url="https://github.com/rustsec/rustsec/tree/main/cargo-audit",
            )
        )
        return

    res = run_cmd(["cargo", "audit"], capture=True, check=False)
    audit_raw = res.stdout or ""
    current_block: dict[str, str] = {}
    before_count = sum(1 for i in items if i.category == "Security")

    def save_block(block: dict[str, str]) -> None:
        if "Crate" not in block:
            return
        crate = block["Crate"]
        version = block.get("Version", "unknown")
        title = block.get("Title", "Security Notice")
        adv_id = block.get("ID", "")
        url = block.get("URL", "")
        solution = block.get("Solution", "")
        warning_type = block.get("Warning", "")
        severity = block.get("Severity", "")

        sev_num_match = re.search(r"(\d+(?:\.\d+)?)", severity)
        sev_score = float(sev_num_match.group(1)) if sev_num_match else 0.0

        if re.search(r"high|critical", severity, re.IGNORECASE) or sev_score >= 7.0:
            prio, order = "Critical", 1
        elif warning_type == "unsound" or ("RUSTSEC" in adv_id and not warning_type):
            prio, order = "High", 2
        elif warning_type in ("unmaintained", "yanked"):
            prio, order = "Medium", 3
        else:
            prio, order = "Low", 4

        details_parts = []
        if adv_id:
            details_parts.append(f"Advisory: {adv_id}")
        if severity:
            details_parts.append(f"Severity: {severity}")
        if warning_type:
            details_parts.append(f"Type: {warning_type}")

        if solution:
            action = solution
        elif warning_type == "unmaintained":
            action = f"Evaluate replacing '{crate}' with an active, maintained alternative."
        elif warning_type == "unsound":
            action = (
                f"Review usage of '{crate}' or check for an upstream patch with "
                f"`cargo update -p {crate}`."
            )
        else:
            action = f"Run: cargo update -p {crate}"

        items.append(
            ActionItem(
                priority=prio,
                priority_order=order,
                category="Security",
                target=f"{crate} v{version}",
                title=title,
                details=" | ".join(details_parts),
                action=action,
                url=url,
            )
        )

    field_re = re.compile(
        r"^(Crate|Version|Title|Date|ID|URL|Severity|Solution|Warning):\s*(.+)$"
    )
    for line in audit_raw.splitlines():
        match = field_re.match(line.strip())
        if not match:
            continue
        key, val = match.group(1), match.group(2).strip()
        if key == "Crate" and current_block:
            save_block(current_block)
            current_block = {}
        current_block[key] = val

    if current_block:
        save_block(current_block)

    sec_count = sum(1 for i in items if i.category == "Security") - before_count
    if sec_count == 0 and re.search(
        r"panicked at|error canonicalizing|error:", audit_raw, re.IGNORECASE
    ):
        err_line = next(
            (ln.strip() for ln in audit_raw.splitlines() if re.search(r"panicked|error", ln, re.IGNORECASE)),
            "Unknown cargo audit error",
        )
        items.append(
            ActionItem(
                priority="High",
                priority_order=2,
                category="Security",
                target="cargo-audit",
                title="cargo audit encountered execution notice",
                details=err_line,
                action="Ensure cargo-audit has permission to read Cargo.lock and ~/.cargo/advisory-db.",
                url="https://rustsec.org",
            )
        )
        log(f"   [!] cargo audit execution notice: {err_line}", Color.YELLOW)
    else:
        log(
            f"   [+] Security audit completed. Discovered {sec_count} security findings.",
            Color.GREEN,
        )


def _run_clippy(items: list[ActionItem], *, allow_install: bool) -> None:
    log("\n[*] Running Clippy Linter across workspace...", Color.YELLOW)
    if not _ensure_rustup_component("clippy", "clippy", allow_install=allow_install):
        return

    res = run_cmd(
        ["cargo", "clippy", "--workspace", "--all-targets", "--message-format=json"],
        capture=True,
        check=False,
    )
    clippy_count = 0
    for raw_line in (res.stdout or "").splitlines():
        trimmed = raw_line.strip()
        if not (trimmed.startswith("{") and trimmed.endswith("}")):
            continue
        try:
            payload = json.loads(trimmed)
        except json.JSONDecodeError:
            continue

        if payload.get("reason") != "compiler-message" or not payload.get("message"):
            continue
        msg = payload["message"]
        level = msg.get("level", "")
        if level not in ("warning", "error"):
            continue

        code_obj = msg.get("code") or {}
        code = code_obj.get("code", "") if isinstance(code_obj, dict) else ""
        rendered = msg.get("message", "")

        spans = msg.get("spans") or []
        if spans and isinstance(spans[0], dict) and spans[0].get("file_name"):
            target = f"{spans[0]['file_name']}:{spans[0].get('line_start', 0)}"
        else:
            target = "Workspace"

        if level == "error" or re.search(r"correctness|suspicious", code):
            prio, order = "High", 2
        elif re.search(r"perf|complexity", code):
            prio, order = "Medium", 3
        else:
            prio, order = "Low", 4

        details = f"Level: {level}" + (f" | Code: {code}" if code else "")
        items.append(
            ActionItem(
                priority=prio,
                priority_order=order,
                category="Clippy",
                target=target,
                title=f"{code}: {rendered}" if code else rendered,
                details=details,
                action=f"Refactor code at {target} to resolve clippy rule.",
                url=f"https://rust-lang.github.io/rust-clippy/master/#{code}" if code else "",
            )
        )
        clippy_count += 1

    log(f"   [+] Clippy completed. Discovered {clippy_count} lint notices.", Color.GREEN)


def _run_coverage(
    items: list[ActionItem],
    output_dir: Path,
    *,
    allow_install: bool,
) -> tuple[str | None, str | None, str | None]:
    log("\n[*] Measuring Unit Test Coverage (cargo llvm-cov)...", Color.YELLOW)
    has_cov = _ensure_tool(
        "cargo-llvm-cov",
        ["cargo", "install", "cargo-llvm-cov"],
        "LLVM Code Coverage",
        allow_install=allow_install,
    )
    if not has_cov:
        items.append(
            ActionItem(
                priority="Medium",
                priority_order=3,
                category="Coverage",
                target="Tooling",
                title="cargo-llvm-cov is not installed",
                details="Code coverage measurement was skipped because cargo-llvm-cov is unavailable.",
                action="Run: cargo install cargo-llvm-cov manually in your terminal.",
                url="https://github.com/taiki-e/cargo-llvm-cov",
            )
        )
        return None, None, None

    cov_html_dir = output_dir / "coverage"
    log("   Running test suite with source-based coverage instrumentation...", Color.GRAY)
    res = run_cmd(
        [
            "cargo",
            "llvm-cov",
            "--workspace",
            "--html",
            "--output-dir",
            str(cov_html_dir),
            "--ignore-filename-regex",
            "tests/",
        ],
        capture=True,
        check=False,
    )
    cov_lines = (res.stdout or "").splitlines()
    coverage_report_rel = "coverage/index.html"
    overall_line: str | None = None
    overall_func: str | None = None

    for line in cov_lines:
        if re.match(r"^TOTAL\s+", line):
            tokens = line.split()
            if len(tokens) >= 10:
                overall_func = tokens[6]
                overall_line = tokens[9]
            break

    file_cov_re = re.compile(
        r"^([a-zA-Z0-9_\\/\.-]+\.rs)\s+.*?\s+(\d+\.\d+)%\s+(\d+)\s+.*?\s+(\d+\.\d+)%"
    )
    for line in cov_lines:
        match = file_cov_re.match(line.strip())
        if not match:
            continue
        file_name = match.group(1)
        line_pct = float(match.group(4))
        if line_pct == 0.0:
            items.append(
                ActionItem(
                    priority="Medium",
                    priority_order=3,
                    category="Coverage",
                    target=file_name,
                    title="0% test coverage for module",
                    details="Module has 0.0% line coverage in tests. No execution paths were verified.",
                    action=f"Add unit or integration tests in tests/ covering {file_name}.",
                )
            )
        elif line_pct < 50.0:
            items.append(
                ActionItem(
                    priority="Low",
                    priority_order=4,
                    category="Coverage",
                    target=file_name,
                    title=f"Low test coverage ({line_pct}%)",
                    details="Line coverage is below 50% for this module.",
                    action="Add additional test cases covering edge cases and branches.",
                )
            )

    if overall_line:
        num_cov = float(overall_line.rstrip("%"))
        if num_cov < 50.0:
            items.append(
                ActionItem(
                    priority="High",
                    priority_order=2,
                    category="Coverage",
                    target="Workspace",
                    title=f"Overall test coverage is below 50% ({overall_line})",
                    details=f"Functions Executed: {overall_func} | Lines Covered: {overall_line}",
                    action="Expand test suites to cover critical untested modules.",
                )
            )
        elif num_cov < 70.0:
            items.append(
                ActionItem(
                    priority="Medium",
                    priority_order=3,
                    category="Coverage",
                    target="Workspace",
                    title=f"Overall test coverage is below 70% ({overall_line})",
                    details=f"Functions Executed: {overall_func} | Lines Covered: {overall_line}",
                    action="Expand test coverage towards the 80%+ threshold.",
                )
            )
        log(
            f"   [+] Coverage analysis complete: {overall_line} lines, {overall_func} functions.",
            Color.GREEN,
        )
    else:
        log(f"   [+] Coverage report generated at {cov_html_dir}", Color.GREEN)

    return overall_line, overall_func, coverage_report_rel


def _run_tech_debt_scan(items: list[ActionItem]) -> int:
    log(
        "\n[*] Scanning for Technical Debt (todo!, unimplemented!, comments, #[allow])...",
        Color.YELLOW,
    )
    crates_dir = REPO_ROOT / "crates"
    debt_count = 0

    macro_re = re.compile(r"\b(todo!|unimplemented!)\s*\(")
    fixme_re = re.compile(r"//\s*(FIXME|HACK)\b:?\s*(.*)$")
    todo_re = re.compile(r"//\s*TODO\b:?\s*(.*)$")
    dead_code_re = re.compile(r"#\[allow\(dead_code\)\]")

    if crates_dir.is_dir():
        for rs_file in sorted(crates_dir.rglob("*.rs")):
            rel_path = rs_file.relative_to(REPO_ROOT).as_posix()
            try:
                content = rs_file.read_text(encoding="utf-8", errors="replace")
            except OSError:
                continue

            for line_num, raw_line in enumerate(content.splitlines(), start=1):
                trimmed = raw_line.strip()
                m_macro = macro_re.search(trimmed)
                if m_macro:
                    items.append(
                        ActionItem(
                            priority="High",
                            priority_order=2,
                            category="TechDebt",
                            target=f"{rel_path}:{line_num}",
                            title=f"Unimplemented code placeholder ({m_macro.group(1)})",
                            details=f"Line: {trimmed}",
                            action="Implement function logic or return a Result/Option error instead of panicking at runtime.",
                        )
                    )
                    debt_count += 1
                    continue

                m_fixme = fixme_re.search(trimmed)
                if m_fixme:
                    debt_type = m_fixme.group(1)
                    debt_desc = m_fixme.group(2).strip() or "Flagged for refactoring"
                    items.append(
                        ActionItem(
                            priority="Medium",
                            priority_order=3,
                            category="TechDebt",
                            target=f"{rel_path}:{line_num}",
                            title=f"{debt_type}: {debt_desc}",
                            details=f"Line: {trimmed}",
                            action="Refactor the workaround or fix the identified flaw.",
                        )
                    )
                    debt_count += 1
                    continue

                m_todo = todo_re.search(trimmed)
                if m_todo:
                    debt_desc = m_todo.group(1).strip() or "Pending implementation"
                    items.append(
                        ActionItem(
                            priority="Low",
                            priority_order=4,
                            category="TechDebt",
                            target=f"{rel_path}:{line_num}",
                            title=f"TODO: {debt_desc}",
                            details=f"Line: {trimmed}",
                            action="Complete the pending work item described in the comment.",
                        )
                    )
                    debt_count += 1
                    continue

                if dead_code_re.search(trimmed):
                    items.append(
                        ActionItem(
                            priority="Low",
                            priority_order=4,
                            category="TechDebt",
                            target=f"{rel_path}:{line_num}",
                            title="Suppressed dead code (#[allow(dead_code)])",
                            details=f"Line: {trimmed}",
                            action="Remove dead code or verify whether it should be part of the public crate API.",
                        )
                    )
                    debt_count += 1

    log(f"   [+] Tech debt scan completed. Discovered {debt_count} debt items.", Color.GREEN)
    return debt_count


def _run_fmt_check(items: list[ActionItem], *, allow_install: bool) -> None:
    log("\n[*] Checking Code Formatting (cargo fmt)...", Color.YELLOW)
    if not _ensure_rustup_component("rustfmt", "fmt", allow_install=allow_install):
        return
    res = run_cmd(["cargo", "fmt", "--all", "--", "--check"], capture=True, check=False)
    if res.returncode != 0:
        items.append(
            ActionItem(
                priority="Low",
                priority_order=4,
                category="Formatting",
                target="Workspace",
                title="Code formatting style discrepancies detected",
                details="One or more files deviate from the workspace rustfmt configuration.",
                action="Run: cargo fmt --all",
            )
        )
        log("   [!] Formatting discrepancies detected.", Color.YELLOW)
    else:
        log("   [+] All workspace files comply with rustfmt.", Color.GREEN)


def _run_machete(items: list[ActionItem], *, allow_install: bool) -> None:
    log("\n[*] Scanning for Unused Dependencies (cargo machete)...", Color.YELLOW)
    has_machete = _ensure_tool(
        "cargo-machete",
        ["cargo", "install", "cargo-machete"],
        "Unused Dependency Scanner",
        allow_install=allow_install,
    )
    if not has_machete:
        return
    res = run_cmd(["cargo", "machete"], capture=True, check=False)
    out = res.stdout or ""
    if "unused dependencies" in out.lower():
        summary = " ".join(
            ln.strip()
            for ln in out.splitlines()
            if "--" in ln or "unused" in ln.lower()
        )
        items.append(
            ActionItem(
                priority="Low",
                priority_order=4,
                category="Dependencies",
                target="Cargo.toml",
                title="Potentially unused dependencies detected",
                details=summary,
                action="Remove unused dependencies from the respective crate's Cargo.toml.",
                url="https://github.com/bnjbvr/cargo-machete",
            )
        )
        log("   [!] Unused dependencies flagged.", Color.YELLOW)
    else:
        log("   [+] No unused dependencies detected.", Color.GREEN)


def _render_html_dashboard(
    *,
    items: list[ActionItem],
    timestamp: str,
    tech_debt_count: int,
    overall_line_cov: str | None,
    coverage_report_rel: str | None,
) -> str:
    crit = sum(1 for i in items if i.priority == "Critical")
    high = sum(1 for i in items if i.priority == "High")
    med = sum(1 for i in items if i.priority == "Medium")
    low = sum(1 for i in items if i.priority == "Low")
    total = len(items)

    row_chunks: list[str] = []
    for item in items:
        prio_lower = item.priority.lower()
        cat_lower = item.category.lower()
        url_html = (
            f"<a href='{html.escape(item.url, quote=True)}' target='_blank' "
            "rel='noopener' class='action-link'>Details &#8599;</a>"
            if item.url
            else ""
        )
        row_chunks.append(
            f"""    <tr class="item-row" data-priority="{prio_lower}" data-category="{cat_lower}">
        <td><span class="badge badge-{prio_lower}">{html.escape(item.priority)}</span></td>
        <td><span class="cat-pill cat-{cat_lower}">{html.escape(item.category)}</span></td>
        <td class="target-cell"><code>{html.escape(item.target)}</code></td>
        <td>
            <div class="item-title">{html.escape(item.title)}</div>
            <div class="item-details">{html.escape(item.details)} {url_html}</div>
        </td>
        <td class="action-cell">
            <div class="action-box">
                <span>{html.escape(item.action)}</span>
            </div>
        </td>
    </tr>"""
        )

    rows_html = (
        "\n".join(row_chunks)
        if row_chunks
        else "<tr><td colspan='5' class='empty-state'>All checks passed! No action items found.</td></tr>"
    )

    if overall_line_cov:
        num_val = float(overall_line_cov.rstrip("%"))
        cov_color = "#238636" if num_val >= 80 else ("#d29922" if num_val >= 60 else "#f85149")
        coverage_card = f"""    <div class="card card-coverage">
        <div class="card-label">Test Coverage</div>
        <div class="card-val" style="color: {cov_color};">{html.escape(overall_line_cov)}</div>
        <div class="coverage-bar-bg"><div class="coverage-bar-fill" style="width: {html.escape(overall_line_cov)}; background: {cov_color};"></div></div>
        <div class="card-sub"><a href="{html.escape(coverage_report_rel or '', quote=True)}" target="_blank" class="action-link">View Full Coverage Report &#8599;</a></div>
    </div>"""
    else:
        coverage_card = """    <div class="card">
        <div class="card-label">Test Coverage</div>
        <div class="card-val" style="font-size: 20px; color: var(--text-muted); margin-top: 15px;">Not Run</div>
        <div class="card-sub">Run without --skip-coverage</div>
    </div>"""

    return f"""<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Splash Engine - Health & Quality Dashboard</title>
    <style>
        :root {{
            --bg: #0d1117; --surface: #161b22; --surface-hover: #1f242c; --border: #30363d;
            --text: #c9d1d9; --text-muted: #8b949e; --text-bright: #f0f6fc;
            --critical: #f85149; --critical-bg: rgba(248, 81, 73, 0.15);
            --high: #f0883e; --high-bg: rgba(240, 136, 62, 0.15);
            --medium: #d29922; --medium-bg: rgba(210, 153, 34, 0.15);
            --low: #58a6ff; --low-bg: rgba(88, 166, 255, 0.12);
            --accent: #238636; --techdebt: #bc8cff;
        }}
        * {{ box-sizing: border-box; margin: 0; padding: 0; }}
        body {{ font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif; background: var(--bg); color: var(--text); line-height: 1.5; padding: 30px; }}
        .container {{ max-width: 1440px; margin: 0 auto; }}
        header {{ display: flex; justify-content: space-between; align-items: center; padding-bottom: 25px; border-bottom: 1px solid var(--border); margin-bottom: 30px; }}
        .header-title h1 {{ font-size: 26px; color: var(--text-bright); font-weight: 700; display: flex; align-items: center; gap: 12px; }}
        .header-title p {{ color: var(--text-muted); font-size: 14px; margin-top: 4px; }}
        .timestamp-badge {{ background: var(--surface); border: 1px solid var(--border); padding: 6px 14px; border-radius: 20px; font-size: 13px; color: var(--text-muted); }}
        .metrics-grid {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 16px; margin-bottom: 30px; }}
        .card {{ background: var(--surface); border: 1px solid var(--border); border-radius: 10px; padding: 20px; position: relative; overflow: hidden; transition: transform 0.15s ease, border-color 0.15s ease; }}
        .card:hover {{ transform: translateY(-2px); border-color: #58a6ff44; }}
        .card-label {{ font-size: 12px; font-weight: 600; text-transform: uppercase; letter-spacing: 0.5px; color: var(--text-muted); }}
        .card-val {{ font-size: 32px; font-weight: 800; margin-top: 6px; color: var(--text-bright); }}
        .card-sub {{ font-size: 12px; color: var(--text-muted); margin-top: 6px; }}
        .coverage-bar-bg {{ width: 100%; height: 6px; background: #21262d; border-radius: 3px; margin-top: 8px; overflow: hidden; }}
        .coverage-bar-fill {{ height: 100%; border-radius: 3px; transition: width 0.3s ease; }}
        .card-critical {{ border-left: 4px solid var(--critical); }} .card-critical .card-val {{ color: var(--critical); }}
        .card-high {{ border-left: 4px solid var(--high); }} .card-high .card-val {{ color: var(--high); }}
        .card-medium {{ border-left: 4px solid var(--medium); }} .card-medium .card-val {{ color: var(--medium); }}
        .card-low {{ border-left: 4px solid var(--low); }} .card-low .card-val {{ color: var(--low); }}
        .card-techdebt {{ border-left: 4px solid var(--techdebt); }} .card-techdebt .card-val {{ color: var(--techdebt); }}
        .card-coverage {{ border-left: 4px solid var(--accent); }}
        .controls {{ display: flex; flex-wrap: wrap; justify-content: space-between; align-items: center; gap: 15px; margin-bottom: 20px; background: var(--surface); padding: 16px 20px; border-radius: 10px; border: 1px solid var(--border); }}
        .filter-group {{ display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }}
        .filter-label {{ font-size: 13px; font-weight: 600; color: var(--text-muted); margin-right: 4px; }}
        .filter-btn {{ background: transparent; border: 1px solid var(--border); color: var(--text); padding: 5px 12px; border-radius: 6px; font-size: 13px; cursor: pointer; transition: all 0.15s ease; }}
        .filter-btn:hover {{ background: var(--surface-hover); color: var(--text-bright); }}
        .filter-btn.active {{ background: #1f6feb; border-color: #388bfd; color: #ffffff; font-weight: 600; }}
        .search-box input {{ background: var(--bg); border: 1px solid var(--border); color: var(--text-bright); padding: 7px 14px; border-radius: 6px; font-size: 13px; width: 260px; outline: none; }}
        .search-box input:focus {{ border-color: #58a6ff; }}
        .table-wrap {{ background: var(--surface); border: 1px solid var(--border); border-radius: 10px; overflow-x: auto; }}
        table {{ width: 100%; border-collapse: collapse; text-align: left; font-size: 14px; }}
        th {{ background: #11151c; padding: 14px 18px; font-weight: 600; color: var(--text-muted); border-bottom: 1px solid var(--border); font-size: 12px; text-transform: uppercase; letter-spacing: 0.5px; }}
        td {{ padding: 14px 18px; border-bottom: 1px solid var(--border); vertical-align: top; }}
        tr:last-child td {{ border-bottom: none; }}
        tr:hover td {{ background: var(--surface-hover); }}
        .badge {{ display: inline-block; padding: 3px 10px; border-radius: 12px; font-size: 12px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.4px; }}
        .badge-critical {{ background: var(--critical-bg); color: var(--critical); border: 1px solid var(--critical); }}
        .badge-high {{ background: var(--high-bg); color: var(--high); border: 1px solid var(--high); }}
        .badge-medium {{ background: var(--medium-bg); color: var(--medium); border: 1px solid var(--medium); }}
        .badge-low {{ background: var(--low-bg); color: var(--low); border: 1px solid var(--low); }}
        .cat-pill {{ display: inline-block; padding: 2px 8px; border-radius: 4px; font-size: 12px; font-weight: 500; background: #21262d; border: 1px solid var(--border); }}
        .cat-security {{ color: #f0883e; }} .cat-clippy {{ color: #79c0ff; }} .cat-coverage {{ color: #2ea043; }}
        .cat-techdebt {{ color: #d2a8ff; }} .cat-formatting {{ color: #a5d6ff; }} .cat-dependencies {{ color: #7ee787; }}
        code {{ font-family: ui-monospace, SFMono-Regular, Consolas, "Liberation Mono", Menlo, monospace; background: rgba(110, 118, 129, 0.2); padding: 2px 6px; border-radius: 4px; font-size: 12px; }}
        .item-title {{ font-weight: 600; color: var(--text-bright); margin-bottom: 4px; }}
        .item-details {{ font-size: 12px; color: var(--text-muted); }}
        .action-box {{ background: rgba(35, 134, 54, 0.12); border-left: 3px solid var(--accent); padding: 8px 12px; border-radius: 4px; font-size: 13px; color: #7ee787; }}
        .action-link {{ color: #58a6ff; text-decoration: none; margin-left: 8px; font-weight: 500; }}
        .action-link:hover {{ text-decoration: underline; }}
        .empty-state {{ text-align: center; padding: 50px 20px; color: #7ee787; font-size: 16px; font-weight: 600; }}
    </style>
</head>
<body>
    <div class="container">
        <header>
            <div class="header-title">
                <h1>&#9889; Splash Engine Health & Quality Dashboard</h1>
                <p>Periodic code quality, security audits, unit test coverage, and technical debt tracking</p>
            </div>
            <div class="timestamp-badge">Generated: {html.escape(timestamp)}</div>
        </header>

        <section class="metrics-grid">
            <div class="card"><div class="card-label">Total Action Items</div><div class="card-val">{total}</div></div>
            <div class="card card-critical"><div class="card-label">Critical</div><div class="card-val">{crit}</div></div>
            <div class="card card-high"><div class="card-label">High</div><div class="card-val">{high}</div></div>
            <div class="card card-medium"><div class="card-label">Medium</div><div class="card-val">{med}</div></div>
            <div class="card card-low"><div class="card-label">Low</div><div class="card-val">{low}</div></div>
            <div class="card card-techdebt"><div class="card-label">Tech Debt</div><div class="card-val">{tech_debt_count}</div><div class="card-sub">TODOs, unimpl, dead code</div></div>
{coverage_card}
        </section>

        <section class="controls">
            <div class="filter-group" id="priority-filters">
                <span class="filter-label">Priority:</span>
                <button class="filter-btn active" data-prio="all">All</button>
                <button class="filter-btn" data-prio="critical">Critical</button>
                <button class="filter-btn" data-prio="high">High</button>
                <button class="filter-btn" data-prio="medium">Medium</button>
                <button class="filter-btn" data-prio="low">Low</button>
            </div>
            <div class="filter-group" id="category-filters">
                <span class="filter-label">Category:</span>
                <button class="filter-btn active" data-cat="all">All</button>
                <button class="filter-btn" data-cat="security">Security</button>
                <button class="filter-btn" data-cat="clippy">Clippy</button>
                <button class="filter-btn" data-cat="coverage">Coverage</button>
                <button class="filter-btn" data-cat="techdebt">Tech Debt</button>
                <button class="filter-btn" data-cat="formatting">Formatting</button>
                <button class="filter-btn" data-cat="dependencies">Dependencies</button>
            </div>
            <div class="search-box">
                <input type="text" id="searchInput" placeholder="Search crate, rule, or issue...">
            </div>
        </section>

        <section class="table-wrap">
            <table id="reportTable">
                <thead>
                    <tr>
                        <th style="width: 110px;">Priority</th>
                        <th style="width: 120px;">Category</th>
                        <th style="width: 220px;">Target</th>
                        <th>Description & Details</th>
                        <th style="width: 380px;">Action Item</th>
                    </tr>
                </thead>
                <tbody>
{rows_html}
                </tbody>
            </table>
        </section>
    </div>

    <script>
        let currentPrio = 'all', currentCat = 'all', searchQuery = '';
        const rows = document.querySelectorAll('.item-row');
        function applyFilters() {{
            rows.forEach(row => {{
                const ok = (currentPrio === 'all' || row.dataset.priority === currentPrio)
                    && (currentCat === 'all' || row.dataset.category === currentCat)
                    && (!searchQuery || row.textContent.toLowerCase().includes(searchQuery));
                row.style.display = ok ? '' : 'none';
            }});
        }}
        document.querySelectorAll('#priority-filters .filter-btn').forEach(btn => {{
            btn.addEventListener('click', () => {{
                document.querySelectorAll('#priority-filters .filter-btn').forEach(b => b.classList.remove('active'));
                btn.classList.add('active');
                currentPrio = btn.dataset.prio;
                applyFilters();
            }});
        }});
        document.querySelectorAll('#category-filters .filter-btn').forEach(btn => {{
            btn.addEventListener('click', () => {{
                document.querySelectorAll('#category-filters .filter-btn').forEach(b => b.classList.remove('active'));
                btn.classList.add('active');
                currentCat = btn.dataset.cat;
                applyFilters();
            }});
        }});
        document.getElementById('searchInput').addEventListener('input', (e) => {{
            searchQuery = e.target.value.toLowerCase().trim();
            applyFilters();
        }});
    </script>
</body>
</html>
"""


def run_health_check(
    *,
    security_only: bool = False,
    clippy_only: bool = False,
    coverage_only: bool = False,
    tech_debt_only: bool = False,
    skip_coverage: bool = False,
    no_open: bool = False,
    no_install: bool = False,
    output_dir: str = "reports",
    emit_json: bool = False,
) -> None:
    """Run the Splash Health, Quality & Audit Suite and generate the HTML dashboard."""
    banner("Splash Engine Suite: Health, Quality & Audit Suite")

    out_path = Path(output_dir)
    if not out_path.is_absolute():
        out_path = REPO_ROOT / out_path
    out_path.mkdir(parents=True, exist_ok=True)

    allow_install = not no_install
    items: list[ActionItem] = []
    overall_line_cov: str | None = None
    overall_func_cov: str | None = None
    coverage_report_rel: str | None = None
    tech_debt_count = 0

    run_all = not (security_only or clippy_only or coverage_only or tech_debt_only)

    if run_all or security_only:
        _run_security_audit(items, allow_install=allow_install)
    if run_all or clippy_only:
        _run_clippy(items, allow_install=allow_install)
    if (run_all and not skip_coverage) or coverage_only:
        overall_line_cov, overall_func_cov, coverage_report_rel = _run_coverage(
            items, out_path, allow_install=allow_install
        )
    if run_all or tech_debt_only:
        tech_debt_count = _run_tech_debt_scan(items)
    if run_all:
        _run_fmt_check(items, allow_install=allow_install)
        _run_machete(items, allow_install=allow_install)

    sorted_items = sorted(items, key=lambda i: (i.priority_order, i.category, i.target))

    crit = sum(1 for i in sorted_items if i.priority == "Critical")
    high = sum(1 for i in sorted_items if i.priority == "High")
    med = sum(1 for i in sorted_items if i.priority == "Medium")
    low = sum(1 for i in sorted_items if i.priority == "Low")

    log("")
    banner("Analysis Summary")
    log(f" Total Action Items: {len(sorted_items)}", Color.WHITE)
    log(f"  - Critical: {crit}", Color.RED)
    log(f"  - High:     {high}", Color.MAGENTA)
    log(f"  - Medium:   {med}", Color.YELLOW)
    log(f"  - Low:      {low}", Color.BLUE)
    if overall_line_cov:
        log(
            f" Test Coverage:    {overall_line_cov} lines ({overall_func_cov} functions)",
            Color.GREEN,
        )
    log(f" Tech Debt Items:  {tech_debt_count}", Color.YELLOW)
    log("=" * 53, Color.CYAN)

    now = datetime.datetime.now()
    timestamp = now.strftime("%Y-%m-%d %H:%M:%S")
    report_stamp = now.strftime("%Y%m%d_%H%M%S")
    report_file = out_path / "health_report.html"
    archive_file = out_path / f"health_report_{report_stamp}.html"

    html_doc = _render_html_dashboard(
        items=sorted_items,
        timestamp=timestamp,
        tech_debt_count=tech_debt_count,
        overall_line_cov=overall_line_cov,
        coverage_report_rel=coverage_report_rel,
    )
    report_file.write_text(html_doc, encoding="utf-8")
    archive_file.write_text(html_doc, encoding="utf-8")

    log("\n[+] HTML Health Dashboard generated successfully at:", Color.GREEN)
    log(f"    {report_file}", Color.CYAN)
    log(f"    {archive_file}", Color.GRAY)

    if emit_json:
        json_file = out_path / "health_report.json"
        payload = {
            "generated_at": timestamp,
            "summary": {
                "total": len(sorted_items),
                "critical": crit,
                "high": high,
                "medium": med,
                "low": low,
                "tech_debt": tech_debt_count,
                "line_coverage": overall_line_cov,
                "function_coverage": overall_func_cov,
            },
            "items": [dataclasses.asdict(item) for item in sorted_items],
        }
        json_file.write_text(json.dumps(payload, indent=2), encoding="utf-8")
        log(f"    {json_file}", Color.GRAY)

    if not no_open:
        if open_in_browser(report_file):
            log("[*] Opening Health Dashboard in browser...", Color.CYAN)
        else:
            log("[*] Headless/CI environment detected; skipping browser launch.", Color.GRAY)
