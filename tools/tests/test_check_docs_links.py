# SPDX-License-Identifier: GPL-2.0-only

import importlib.util
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

TOOL_PATH = Path(__file__).resolve().parents[1] / "check_docs_links.py"


def load_module():
    spec = importlib.util.spec_from_file_location("check_docs_links", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    sys.modules["check_docs_links"] = mod
    spec.loader.exec_module(mod)
    return mod


MOD = load_module()


class CheckDocsLinksTests(unittest.TestCase):
    def test_strip_ignored_lines_preserves_line_numbers(self):
        text = "\n".join([
            "# Title",
            "```md",
            "[ignored](missing.md)",
            "```",
            "~~~",
            "[ignored2](missing2.md)",
            "~~~",
            "before <!-- inline --> after",
            "start <!-- multi",
            "[ignored3](missing3.md)",
            "end --> visible",
            "last",
        ])
        out = MOD._strip_ignored_lines(text)
        self.assertEqual(len(out), 12)
        self.assertEqual(out[0], "# Title")
        self.assertEqual(out[2], "")
        self.assertEqual(out[5], "")
        self.assertEqual(out[7], "before  after")
        self.assertEqual(out[8], "start ")
        self.assertEqual(out[9], "")
        self.assertEqual(out[10], " visible")
        self.assertEqual(out[11], "last")

    def test_strip_inline_code_ignores_backtick_paths(self):
        line = "See `../reference/missing.md` and [real](docs/ok.md)."
        self.assertEqual(MOD._strip_inline_code(line), "See  and [real](docs/ok.md).")

    def test_extract_anchors_handles_duplicates_html_and_cjk(self):
        lines = [
            "# Overview",
            "## 兼容性矩阵",
            "## Repeat",
            "## Repeat",
            '<a id="custom-id"></a>',
            '<a name="legacy-name"></a>',
        ]
        anchors = MOD.extract_anchors(lines)
        self.assertIn("overview", anchors)
        self.assertIn("兼容性矩阵", anchors)
        self.assertIn("repeat", anchors)
        self.assertIn("repeat-1", anchors)
        self.assertIn("custom-id", anchors)
        self.assertIn("legacy-name", anchors)

    def test_parse_markdown_and_html_targets(self):
        self.assertEqual(
            MOD._parse_markdown_targets("[a](ok.md) ![i](<dir/img 1.png>)"),
            ["ok.md", "dir/img 1.png"],
        )
        self.assertEqual(
            MOD._parse_markdown_targets("[ref]: <docs/ref.md#sec>"),
            ["docs/ref.md#sec"],
        )
        self.assertEqual(MOD._parse_markdown_targets("[^1]: docs/note.md"), [])
        self.assertEqual(
            MOD._parse_html_targets('<a href="guide.md">x</a><img src="pic.png" />'),
            ["guide.md", "pic.png"],
        )

    def _run_main(self, argv):
        with mock.patch.object(sys, "argv", ["check_docs_links.py", *argv]):
            return MOD.main()

    def test_check_file_and_main_with_baseline(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            (root / "docs").mkdir()
            (root / "tools").mkdir()
            (root / "docs" / "target.md").write_text("# Target Heading\n", encoding="utf-8")
            (root / "README.md").write_text(
                "\n".join([
                    "[ok](docs/target.md#target-heading)",
                    "[ext](https://example.com/nope)",
                    "[escape](../../outside.md)",
                    "`[code](missing-in-code.md)`",
                    "[known](docs/missing-known.md)",
                ]) + "\n",
                encoding="utf-8",
            )
            # Without baseline: fails on docs/missing-known.md.
            self.assertEqual(self._run_main(["--root", str(root)]), 1)

            # With baseline matching docs/missing-known.md: passes.
            (root / "tools" / "docs-link-baseline.txt").write_text(
                "# pre-existing\nREADME.md: missing target docs/missing-known.md\n",
                encoding="utf-8",
            )
            self.assertEqual(self._run_main(["--root", str(root)]), 0)
            # --no-baseline surfaces the baseline entry again.
            self.assertEqual(self._run_main(["--root", str(root), "--no-baseline"]), 1)

            # Missing heading anchor fails even when target file exists.
            (root / "docs" / "bad-anchor.md").write_text(
                "[bad](target.md#no-such-anchor)\n",
                encoding="utf-8",
            )
            self.assertEqual(self._run_main(["--root", str(root)]), 1)


if __name__ == "__main__":
    unittest.main()
