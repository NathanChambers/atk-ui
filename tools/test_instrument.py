import json
from pathlib import Path
import unittest

from instrument import replay

FIXTURES = Path(__file__).resolve().parents[1] / "tests" / "fixtures"


class PanelTest(unittest.TestCase):
    def test_round_trip(self):
        config = json.loads((FIXTURES / "panel.json").read_text())
        rows = [{"time": 0, "mode": "PARK", "speed": 0, "charge": 82},
                {"time": .6, "mode": "DRIVE", "speed": 24, "charge": 82},
                {"time": 1, "mode": "DRIVE", "speed": 32, "charge": 81}]
        project = Path(replay(config, rows)["project"])
        config["session"] = "replay"
        frames = replay(config, rows, project / "panel-001.png", project)["frames"]
        self.assertEqual(frames[1]["metrics"]["speed"]["mean_rgb_error"], 0)
        self.assertGreater(frames[2]["metrics"]["speed"]["mean_rgb_error"], 0)
        self.assertGreater(frames[2]["metrics"]["charge"]["mean_rgb_error"], 0)
        self.assertFalse(frames[1]["metrics"]["charge"]["touches_edge"])
        self.assertLess(frames[1]["metrics"]["charge"]["ink_height_mm"], 24)
        self.assertGreater(frames[1]["metrics"]["speed"]["arcmin"], 100)
        self.assertEqual(frames[0]["text"]["mode"], "PARK")

    def test_bad_region(self):
        config = json.loads((FIXTURES / "panel.json").read_text())
        config["bindings"]["speed"]["region_px"] = [-1, 0, 22, 22]
        with self.assertRaises(ValueError):
            replay(config, [{"time": 0}])


if __name__ == "__main__":
    unittest.main()
