import importlib.util
import os
import unittest

spec = importlib.util.spec_from_file_location(
    "install_startup", os.path.join(os.path.dirname(__file__), "install-startup.py"))
m = importlib.util.module_from_spec(spec)
spec.loader.exec_module(m)


class Tests(unittest.TestCase):
    def test_run_value(self):
        self.assertEqual(m.build_run_value(r"C:\a b\rustcord.exe"), r'"C:\a b\rustcord.exe" --minimized')

    def test_approved_bytes(self):
        e, d = m.approved_bytes(True), m.approved_bytes(False)
        self.assertEqual(len(e), 12)
        self.assertEqual(e, b"\x02" + bytes(11))
        self.assertEqual(d, b"\x03" + bytes(11))

    def test_default_exe(self):
        self.assertEqual(m.default_exe({"LOCALAPPDATA": "X"}), os.path.join("X", "Programs", "RustCord", "rustcord.exe"))
        with self.assertRaises(ValueError):
            m.default_exe({})


if __name__ == "__main__":
    unittest.main()
