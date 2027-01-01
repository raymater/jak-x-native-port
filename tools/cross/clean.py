#!/usr/bin/env python3
"""clean.py program…: blanks out, at the same length, the folders of this computer that the compiler left in a program made for others."""
import os, re, sys
for p in sys.argv[1:]:
    b = open(p, "rb").read(); n = 0
    for folder in {os.path.expanduser("~"), os.getcwd(), os.environ.get("CARGO_TARGET_DIR") or os.getcwd()}:
        f = folder.encode(); n += b.count(f); b = b.replace(f, b"/" + b"x" * (len(f) - 1))
    open(p, "wb").write(b); left = b.count(os.path.basename(os.path.expanduser("~")).encode()); print(f"{p}: {n} folders blanked, {left} left"); sys.exit(1) if left else None
