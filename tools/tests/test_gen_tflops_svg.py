# SPDX-License-Identifier: GPL-2.0-only

import importlib.util
from pathlib import Path
import sys
import unittest
import xml.etree.ElementTree as ET

TOOL_PATH = Path(__file__).resolve().parents[1] / "gen_tflops_svg.py"


def load_module():
    spec = importlib.util.spec_from_file_location("gen_tflops_svg", TOOL_PATH)
    mod = importlib.util.module_from_spec(spec)
    sys.modules["gen_tflops_svg"] = mod
    spec.loader.exec_module(mod)
    return mod


MOD = load_module()


class GenTflopsSvgTests(unittest.TestCase):
    def test_value_pair_handles_scalars_pairs_and_rejects_invalid(self):
        self.assertEqual(MOD.value_pair(10), (10.0, 10.0))
        self.assertEqual(MOD.value_pair(12.5), (12.5, 12.5))
        self.assertEqual(MOD.value_pair([10, 20]), (10.0, 20.0))
        self.assertEqual(MOD.value_pair((1.5, 3)), (1.5, 3.0))
        for bad in (True, False, None, "10", [10], [10, 20, 30], [True, 1], (1, "2")):
            self.assertIsNone(MOD.value_pair(bad), repr(bad))

    def test_text_width_and_bar_clamping(self):
        self.assertAlmostEqual(MOD.text_width("AB"), 12.4)
        self.assertGreater(MOD.text_width("中"), MOD.text_width("A"))
        rect = MOD.bar(10.0, 20.0, -5.0, 9, "g30")
        self.assertIn('width="0.0"', rect)
        self.assertIn('class="g30"', rect)

    def test_render_produces_valid_svg_for_all_precisions(self):
        cases = [
            ("fp16", "zh", "理论解锁上限 · FP16"),
            ("fp16", "en", "Theoretical post-unlock ceiling · FP16"),
            ("fp32", "en", "Theoretical post-unlock ceiling · FP32"),
            ("tf32", "zh", "理论解锁上限 · TF32"),
            ("fp8", "en", "Theoretical post-unlock ceiling · FP8"),
        ]
        for precision, lang, title_substr in cases:
            svg = MOD.render(precision, top=5, lang=lang)
            root = ET.fromstring(svg)
            self.assertTrue(root.tag.endswith("svg"), precision)
            self.assertIn(title_substr, svg)


if __name__ == "__main__":
    unittest.main()
