#!/usr/bin/env python3
"""Install RustCord: kill running instance, silent setup, register startup, relaunch.

Usage:
  python scripts/install.py [--setup PATH] [--exe PATH] [--interactive] [--timeout SEC]
                            [--no-startup] [--no-launch] [--minimized-launch]
                            [--disable-discord] [--remove]

Default setup: newest dist/RustCordSetup-*.exe under the repo root.
Default exe: %LOCALAPPDATA%\\Programs\\RustCord\\rustcord.exe
--remove only deletes the startup registry values (no kill, no install).
Exit: 0 ok, 1 error (one-line reason on stderr; non-Windows included).
"""
import argparse
import os
import pathlib
import re
import subprocess
import sys
import time

RUN_KEY = r"Software\Microsoft\Windows\CurrentVersion\Run"
APPROVED = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved"
APPROVED_RUN = APPROVED + r"\Run"
APPROVED_FOLDER = APPROVED + r"\StartupFolder"
NAME = "RustCord"
REPO = pathlib.Path(__file__).resolve().parent.parent
KILL_IMAGES = ("rustcord.exe", "RustCordSetup*.exe")


def build_run_value(exe):
    return '"%s" --minimized' % exe


def approved_bytes(enabled):
    """StartupApproved value: 12 bytes, first 0x02 enabled / 0x03 disabled."""
    return bytes([2 if enabled else 3]) + bytes(11)


def default_exe(env=os.environ):
    base = env.get("LOCALAPPDATA")
    if not base:
        raise ValueError("LOCALAPPDATA is not set; pass --exe PATH")
    return os.path.join(base, "Programs", "RustCord", "rustcord.exe")


def version_key(path):
    """Sort key: numeric runs compare as ints (0.10.0 > 0.9.0)."""
    name = os.path.basename(str(path))
    return [(0, int(t)) if t.isdigit() else (1, t) for t in re.split(r"(\d+)", name) if t]


def pick_setup(paths):
    paths = list(paths)
    return max(paths, key=version_key) if paths else None


def find_setup(repo=REPO):
    return pick_setup((repo / "dist").glob("RustCordSetup-*.exe"))


def setup_args(interactive):
    return ["--no-launch"] if interactive else ["/S", "--no-launch"]


def launch_flags():
    # DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP (numeric: constants are Windows-only)
    return 0x00000008 | 0x00000200


def launch_args(exe, minimized):
    return [exe, "--minimized"] if minimized else [exe]


def kill_all():
    for image in KILL_IMAGES:
        r = subprocess.run(["taskkill", "/F", "/IM", image], capture_output=True)
        if r.returncode not in (0, 128):  # 128 = process not found
            raise OSError("taskkill %s exit %d" % (image, r.returncode))
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        out = subprocess.run(["tasklist", "/FI", "IMAGENAME eq rustcord.exe", "/NH"],
                             capture_output=True, text=True).stdout
        if "rustcord.exe" not in out.lower():
            return
        time.sleep(0.5)
    raise OSError("rustcord.exe still running after 10 s")


def run_setup(setup, interactive, timeout):
    p = subprocess.Popen([str(setup)] + setup_args(interactive))
    try:
        code = p.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        p.kill()
        raise OSError("setup timed out after %s s" % timeout)
    if code != 0:
        raise OSError("setup exit code %d" % code)


def main(argv=None):
    p = argparse.ArgumentParser(description="Install RustCord (silent by default) and register startup.")
    p.add_argument("--setup", help="setup exe (default: newest dist/RustCordSetup-*.exe)")
    p.add_argument("--exe", help="path to installed rustcord.exe")
    p.add_argument("--interactive", action="store_true", help="run setup without /S")
    p.add_argument("--timeout", type=float, default=120, help="setup timeout in seconds (default 120)")
    p.add_argument("--no-startup", action="store_true", help="skip startup registration")
    p.add_argument("--no-launch", action="store_true", help="do not start RustCord afterwards")
    p.add_argument("--minimized-launch", action="store_true", help="launch with --minimized")
    p.add_argument("--disable-discord", action="store_true", help="mark Discord's startup entries disabled")
    p.add_argument("--remove", action="store_true", help="remove RustCord's startup entries only")
    args = p.parse_args(argv)
    if sys.platform != "win32":
        print("install: Windows only", file=sys.stderr)
        return 1
    import winreg

    def set_value(key, name, kind, data):
        with winreg.CreateKeyEx(winreg.HKEY_CURRENT_USER, key, 0, winreg.KEY_SET_VALUE) as k:
            winreg.SetValueEx(k, name, 0, kind, data)

    def del_value(key, name):
        try:
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key, 0, winreg.KEY_SET_VALUE) as k:
                winreg.DeleteValue(k, name)
        except FileNotFoundError:
            pass

    try:
        exe = args.exe or default_exe()
        if not args.remove:
            setup = pathlib.Path(args.setup) if args.setup else find_setup()
            if not setup or not setup.is_file():
                raise ValueError("no setup exe found (pass --setup PATH or build dist/RustCordSetup-*.exe)")
            print("step 1: setup = %s" % setup)
            kill_all()
            print("step 2: killed running rustcord.exe / RustCordSetup*.exe")
            run_setup(setup, args.interactive, args.timeout)
            print("step 3: setup finished (%s)" % ("interactive" if args.interactive else "silent"))
        if args.remove:
            del_value(RUN_KEY, NAME)
            print("removed HKCU\\%s\\%s" % (RUN_KEY, NAME))
            del_value(APPROVED_RUN, NAME)
            print("removed HKCU\\%s\\%s" % (APPROVED_RUN, NAME))
        elif not args.no_startup:
            if not os.path.isfile(exe):
                print("install: warning: %s not found" % exe)
            set_value(RUN_KEY, NAME, winreg.REG_SZ, build_run_value(exe))
            print("step 4: set HKCU\\%s\\%s = %s" % (RUN_KEY, NAME, build_run_value(exe)))
            # Always rewritten: Windows or an uninstall may have flipped it to 03.
            set_value(APPROVED_RUN, NAME, winreg.REG_BINARY, approved_bytes(True))
            print("set HKCU\\%s\\%s = enabled (02)" % (APPROVED_RUN, NAME))
        if args.disable_discord:
            set_value(APPROVED_RUN, "Discord", winreg.REG_BINARY, approved_bytes(False))
            print("set HKCU\\%s\\Discord = disabled (03)" % APPROVED_RUN)
            set_value(APPROVED_FOLDER, "Discord.lnk", winreg.REG_BINARY, approved_bytes(False))
            print("set HKCU\\%s\\Discord.lnk = disabled (03)" % APPROVED_FOLDER)
        if not args.remove and not args.no_launch:
            subprocess.Popen(launch_args(exe, args.minimized_launch), creationflags=launch_flags(),
                             close_fds=True, stdin=subprocess.DEVNULL,
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            print("step 5: launched %s" % exe)
    except (OSError, ValueError) as e:
        print("install: %s" % e, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
