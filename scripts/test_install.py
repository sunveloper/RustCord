import importlib.util
import os
import unittest

spec = importlib.util.spec_from_file_location(
    "install", os.path.join(os.path.dirname(__file__), "install.py"))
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

    def test_pick_setup_version_aware(self):
        ps = ["d/RustCordSetup-0.9.0.exe", "d/RustCordSetup-0.10.0.exe", "d/RustCordSetup-0.2.1.exe"]
        self.assertEqual(m.pick_setup(ps), "d/RustCordSetup-0.10.0.exe")
        self.assertIsNone(m.pick_setup([]))

    def test_setup_args(self):
        self.assertEqual(m.setup_args(False), ["/S", "--no-launch"])
        self.assertEqual(m.setup_args(True), ["--no-launch"])

    def test_launch(self):
        self.assertEqual(m.launch_flags(), 0x208)
        self.assertEqual(m.launch_args("x", False), ["x"])
        self.assertEqual(m.launch_args("x", True), ["x", "--minimized"])


if __name__ == "__main__":
    unittest.main()
