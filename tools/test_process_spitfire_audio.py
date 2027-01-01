import sys
import unittest
from pathlib import Path
import numpy as np
sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).parent))
from process_spitfire_audio import RATE, select_loop, metrics

class LoopTests(unittest.TestCase):
    def test_selects_sustained_tail_and_preserves_stereo(self):
        t = np.arange(4*RATE)/RATE
        phase = np.where(t < 2, 2*np.pi*(70*t+30*t*t), 2*np.pi*260 + 2*np.pi*190*(t-2))
        mono = .2*np.sin(phase)
        x = np.column_stack((mono, mono*.8))
        y, selection = select_loop(x, 0)
        self.assertGreaterEqual(selection['start_seconds'], 2)
        self.assertLess(metrics(y)['seam_to_internal_p99'], 1.5)
        np.testing.assert_allclose(y[:, 1], y[:, 0]*.8, atol=1e-14)
        again, other = select_loop(x, 0)
        np.testing.assert_array_equal(y, again)
        self.assertEqual(selection, other)

    def test_idle_exclusion_and_short_input(self):
        t = np.arange(3*RATE)/RATE
        x = np.column_stack((.2*np.sin(2*np.pi*100*t),)*2)
        _, selection = select_loop(x, 1.05)
        self.assertGreaterEqual(selection['start_seconds'], 1.05)
        with self.assertRaises(ValueError):
            select_loop(x[:RATE], 1.05)

if __name__ == '__main__':
    unittest.main()

