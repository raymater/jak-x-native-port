#!/usr/bin/env python3
"""old_check.py program folder: is every function this 32-bit program asks for in Windows 2000 (the lists made by old_libs.py)? Also writes the version of the system it says it needs."""
import os, struct, sys
p, libs = sys.argv[1:3]; b = bytearray(open(p, "rb").read()); u = lambda o, f="<I": struct.unpack_from(f, b, o)[0]; pe = u(60); n, opt = u(pe + 6, "<H"), pe + 24; sect = opt + u(pe + 20, "<H")
def at(r): return next(r - u(s + 12) + u(s + 20) for s in (sect + 40 * i for i in range(n)) if u(s + 12) <= r < u(s + 12) + max(u(s + 8), u(s + 16)))
def text(o): return b[o:b.index(0, o)].decode()
bad = []; d = at(u(opt + 104)); count = 0
while u(d + 12):
    dll = text(at(u(d + 12))).lower(); f = os.path.join(libs, dll.removesuffix(".dll").removesuffix(".drv") + ".def"); known = {l.split("@")[0].strip() for l in open(f)} if os.path.exists(f) else None; t = at(u(d) or u(d + 16))
    while u(t):
        name = text(at(u(t)) + 2) if not u(t) >> 31 else f"#{u(t) & 65535}"; count += 1
        if known is None or name not in known: bad.append(f"{dll}: {name}")
        t += 4
    d += 20
struct.pack_into("<HH", b, opt + 40, 5, 0); struct.pack_into("<HH", b, opt + 48, 5, 0); open(p, "wb").write(b)
print(f"{p}: {count} functions, {len(bad)} that Windows 2000 lacks"); print("\n".join(bad)); sys.exit(bool(bad))
