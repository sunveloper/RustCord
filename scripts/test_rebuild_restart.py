"""Stubbed tests: a temp copy of the wrapper and script, fake build, install and app.

REBUILD_TEST turns off UAC and the failure pause, so nothing real is touched.
"""
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time
import unittest

REPO = pathlib.Path(__file__).resolve().parent.parent
FILES = ("rebuild_restart.cmd", "scripts/rebuild_restart.ps1")
HOSTS = [h for h in ("pwsh", "powershell") if shutil.which(h)]


@unittest.skipUnless(sys.platform == "win32", "Windows only")
class Tests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = pathlib.Path(tmp.name)
        (self.root / "scripts").mkdir()
        (self.root / "bin").mkdir()
        for f in FILES:
            shutil.copy(REPO / f, self.root / f)
        self.stub("build-installer.cmd", '@echo off\n>>"%~dp0log.txt" echo build\nexit /b %BUILD_RC%\n')
        self.stub("scripts/install.py",
                  "import os, pathlib, sys\n"
                  "with open(pathlib.Path(__file__).parent.parent / 'log.txt', 'a') as f:\n"
                  "    f.write('install %s\\n' % ' '.join(sys.argv[1:]))\n"
                  "sys.exit(int(os.environ['INSTALL_RC']))\n")
        self.stub("app.cmd", '@echo off\n>>"%~dp0log.txt" echo launch\nexit 0\n')
        # PSModulePath: powershell 5 must not inherit pwsh 7's.
        self.env = {k: v for k, v in os.environ.items() if k.upper() != "PSMODULEPATH"}
        self.env.update(REBUILD_TEST="1", REBUILD_TEST_APP=str(self.root / "app.cmd"),
                        BUILD_RC="0", INSTALL_RC="0", TEMP=str(self.root))

    def stub(self, name, text):
        (self.root / name).write_text(text)

    def run_cmd(self, argv, **env):
        log = self.root / "log.txt"
        log.unlink(missing_ok=True)
        r = subprocess.run(argv, env={**self.env, **env}, capture_output=True, text=True,
                           stdin=subprocess.DEVNULL, timeout=120)
        # The app is started without waiting: give its stub time to log.
        end = time.monotonic() + (15 if r.returncode == 0 else 0)
        while True:
            lines = [s.strip() for s in log.read_text().splitlines()] if log.exists() else []
            if "launch" in lines or time.monotonic() >= end:
                break
            time.sleep(0.1)
        return r.returncode, lines, r.stdout + r.stderr

    def wrapper(self, **env):
        return self.run_cmd(["cmd", "/c", str(self.root / "rebuild_restart.cmd")], **env)

    def path_without_pwsh(self):
        system = pathlib.Path(os.environ["SystemRoot"]) / "System32"
        return os.pathsep.join(map(str, (system, system / "WindowsPowerShell" / "v1.0",
                                         pathlib.Path(sys.executable).parent)))

    ALL = ["build", "install --no-launch", "launch"]

    def test_both_hosts(self):
        self.assertTrue(HOSTS)
        for host in HOSTS:
            with self.subTest(host=host):
                code, log, out = self.run_cmd([host, "-NoProfile", "-ExecutionPolicy", "Bypass",
                                               "-File", str(self.root / FILES[1])])
                self.assertEqual((code, log), (0, self.ALL), out)

    def test_wrapper_order(self):
        code, log, out = self.wrapper()
        self.assertEqual((code, log), (0, self.ALL), out)
        self.assertNotIn("using powershell", out)

    def test_build_failure_stops_and_does_not_rerun(self):
        code, log, out = self.wrapper(BUILD_RC="7")
        self.assertEqual((code, log), (7, ["build"]), out)
        self.assertIn("step 1: build failed, exit 7", out)

    def test_install_failure_stops_before_launch(self):
        code, log, out = self.wrapper(INSTALL_RC="3")
        self.assertEqual((code, log), (3, ["build", "install --no-launch"]), out)
        self.assertIn("step 2: install failed, exit 3", out)

    def test_declined_uac_does_not_rerun(self):
        code, log, out = self.wrapper(REBUILD_TEST="declined")
        self.assertEqual((code, log), (1223, []), out)
        self.assertNotIn("using powershell", out)

    def test_pwsh_missing(self):
        code, log, out = self.wrapper(PATH=self.path_without_pwsh())
        self.assertEqual((code, log), (0, self.ALL), out)
        self.assertIn("PowerShell 5", out)

    def test_pwsh_errors_before_steps(self):
        self.stub("bin/pwsh.cmd", "@exit /b 9\n")
        path = str(self.root / "bin") + os.pathsep + self.path_without_pwsh()
        code, log, out = self.wrapper(PATH=path)
        self.assertEqual((code, log), (0, self.ALL), out)
        self.assertIn("using powershell", out)
        self.assertIn("PowerShell 5", out)

    def test_ascii_crlf(self):
        for f in FILES:
            data = (REPO / f).read_bytes()
            data.decode("ascii")
            self.assertEqual(data.count(b"\n"), data.count(b"\r\n"), f)


if __name__ == "__main__":
    unittest.main()
