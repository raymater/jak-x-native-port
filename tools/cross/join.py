# join.py program output name=file… : an installer with what it carries (see src/installer/parts.rs).
import os, shutil, sys
new = sys.argv[2] + ".new" # then put in its place: the former one may be in use
with open(new, "wb") as o:
    t = ""; shutil.copyfileobj(open(sys.argv[1], "rb"), o, 1 << 22)
    for a in sys.argv[3:]:
        name, f = a.split("=", 1); at = o.tell(); shutil.copyfileobj(open(f, "rb"), o, 1 << 22); t += "%d %d %s\n" % (at, o.tell() - at, name)
    t = t.encode(); o.write(t + len(t).to_bytes(4, "little") + b"JAKXPART"); assert o.tell() < 2 << 30, "too large for a program of the old Windows"; print(sys.argv[2], o.tell(), "bytes")
os.chmod(new, 0o755); os.replace(new, sys.argv[2])
