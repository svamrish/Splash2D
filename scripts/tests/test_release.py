"""Unit tests for Splash2D release SemVer calculation and branch parsing."""

from __future__ import annotations

import sys
import unittest
from pathlib import Path
from unittest import mock

_SCRIPTS_DIR = Path(__file__).resolve().parent.parent
if str(_SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(_SCRIPTS_DIR))

from lib import release  # noqa: E402


class TestReleaseSemVer(unittest.TestCase):
    def test_major_resets_minor_and_patch_to_zero(self) -> None:
        with (
            mock.patch.object(release, "_latest_v_tag", return_value="v1.4.9"),
            mock.patch.object(release, "_read_workspace_version", return_value="0.1.0"),
        ):
            self.assertEqual(
                release.compute_next_version(branch="release/major/v2"),
                "2.0.0",
            )

    def test_minor_keeps_major_and_resets_patch_to_zero(self) -> None:
        with (
            mock.patch.object(release, "_latest_v_tag", return_value="v1.4.9"),
            mock.patch.object(release, "_read_workspace_version", return_value="0.1.0"),
        ):
            self.assertEqual(
                release.compute_next_version(branch="release/minor/charts-v2"),
                "1.5.0",
            )

    def test_patch_keeps_major_and_minor(self) -> None:
        with (
            mock.patch.object(release, "_latest_v_tag", return_value="v1.4.9"),
            mock.patch.object(release, "_read_workspace_version", return_value="0.1.0"),
        ):
            self.assertEqual(
                release.compute_next_version(branch="release/patch/fix-ticks"),
                "1.4.10",
            )

    def test_latest_v_tag_sorts_numerically(self) -> None:
        fake = mock.Mock(returncode=0, stdout="v0.2.0\nv0.10.1\nv0.9.9\nv1.2.3\nv1.10.0\nnot-a-tag\n")
        with mock.patch.object(release, "run_cmd", return_value=fake):
            self.assertEqual(release._latest_v_tag(), "v1.10.0")

    def test_invalid_branch_rejected(self) -> None:
        with self.assertRaises(ValueError):
            release.compute_next_version(branch="feature/foo")
        with self.assertRaises(ValueError):
            release.compute_next_version(branch="release/hotfix/foo")


if __name__ == "__main__":
    unittest.main()
