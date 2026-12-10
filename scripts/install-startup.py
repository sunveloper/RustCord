#!/usr/bin/env python3
"""Register RustCord for Windows logon with --minimized (HKCU, no admin).

Usage:
  python scripts/install-startup.py [--exe PATH] [--disable-discord] [--remove]

Default exe: %LOCALAPPDATA%\\Programs\\RustCord\\rustcord.exe
Exit: 0 ok, 1 error (one-line reason on stderr; non-Windows included).
"""
import argparse
import os
import sys

RUN_KEY = r"Software\Microsoft\Windows\CurrentVersion\Run"
APPROVED = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved"
APPROVED_RUN = APPROVED + r"\Run"
APPROVED_FOLDER = APPROVED + r"\StartupFolder"
NAME = "RustCord"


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


def main(argv=None):
    p = argparse.ArgumentParser(description="Register RustCord at Windows logon.")
    p.add_argument("--exe", help="path to rustcord.exe")
    p.add_argument("--disable-discord", action="store_true", help="mark Discord's startup entries disabled")
    p.add_argument("--remove", action="store_true", help="remove RustCord's startup entries")
    args = p.parse_args(argv)
    if sys.platform != "win32":
        print("install-startup: Windows only", file=sys.stderr)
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
        if args.remove:
            del_value(RUN_KEY, NAME)
            print("removed HKCU\\%s\\%s" % (RUN_KEY, NAME))
            del_value(APPROVED_RUN, NAME)
            print("removed HKCU\\%s\\%s" % (APPROVED_RUN, NAME))
        else:
            exe = args.exe or default_exe()
            if not os.path.isfile(exe):
                print("install-startup: warning: %s not found" % exe)
            set_value(RUN_KEY, NAME, winreg.REG_SZ, build_run_value(exe))
            print("set HKCU\\%s\\%s = %s" % (RUN_KEY, NAME, build_run_value(exe)))
            # Always rewritten: Windows or an uninstall may have flipped it to 03.
            set_value(APPROVED_RUN, NAME, winreg.REG_BINARY, approved_bytes(True))
            print("set HKCU\\%s\\%s = enabled (02)" % (APPROVED_RUN, NAME))
        if args.disable_discord:
            set_value(APPROVED_RUN, "Discord", winreg.REG_BINARY, approved_bytes(False))
            print("set HKCU\\%s\\Discord = disabled (03)" % APPROVED_RUN)
            set_value(APPROVED_FOLDER, "Discord.lnk", winreg.REG_BINARY, approved_bytes(False))
            print("set HKCU\\%s\\Discord.lnk = disabled (03)" % APPROVED_FOLDER)
    except (OSError, ValueError) as e:
        print("install-startup: %s" % e, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
