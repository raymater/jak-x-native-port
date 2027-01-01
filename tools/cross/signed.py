# signed.py file… : are these programs whole, and signed by Microsoft? (Authenticode, checked with openssl.) The programs are only read, never run.
import hashlib, os, subprocess, sys, tempfile
ROOTS = {"a43489159a520f0d93d032ccaf37e7fe20a8b419", "cdd4eeae6000ac7f40c3802c171e30148030c072", "8f43288ad272f3103b6fb1428485ea3014c0bcfe"} # SHA-1 of Microsoft's own root certificates: 1997, 2001, 2011
HASH = {"2a864886f70d0205": "md5", "2b0e03021a": "sha1", "608648016503040201": "sha256"}
SIGNED = {"2a864886f70d010104": "md5", "2a864886f70d010105": "sha1", "2b0e03021d": "sha1", "2a864886f70d01010b": "sha256"}
def node(b, at=0): # one element: tag, where it begins, where its contents begin and end
    n = b[at + 1]; c = at + 2
    if n & 128: k = n & 127; n = int.from_bytes(b[c:c + k], "big"); c += k
    return b[at], at, c, c + n
def inside(b, n):
    at, out = n[2], []
    while at < n[3]: out.append(node(b, at)); at = out[-1][3]
    return out
def raw(b, n): return b[n[1]:n[3]]
def value(b, n): return b[n[2]:n[3]]
def ssl(*a): return subprocess.run(["openssl", *a], capture_output=True, text=True)
def check(path, extra):
    b = open(path, "rb").read(); pe = int.from_bytes(b[60:64], "little"); assert b[:2] == b"MZ" and b[pe:pe + 4] == b"PE\0\0", "not a program"
    opt = pe + 24; entry = opt + (112 if b[opt:opt + 2] == b"\x0b\x02" else 96) + 32; at, size = (int.from_bytes(b[entry + i:entry + i + 4], "little") for i in (0, 4)); assert size, "no signature"
    assert at + size == len(b), "something follows the signature"
    body = b[:opt + 64] + b[opt + 68:entry] + b[entry + 8:at]; s = b[at + 8:at + int.from_bytes(b[at:at + 4], "little")]
    signed = inside(s, inside(s, inside(s, node(s))[1])[0]); content = inside(s, signed[2]); spc = inside(s, content[1])[0]; digest = inside(s, inside(s, spc)[1]); h = HASH[value(s, inside(s, digest[0])[0]).hex()]
    assert hashlib.new(h, body).digest() == value(s, digest[1]), "the program was changed"
    certs = [raw(s, c) for n in signed if n[0] == 0xa0 for c in inside(s, n)]; who = inside(s, inside(s, signed[-1])[0]); issuer = value(s, who[1]); h2 = HASH[value(s, inside(s, who[2])[0]).hex()]; attrs = who[3]; assert attrs[0] == 0xa0
    said = {value(s, inside(s, a)[0]).hex(): inside(s, inside(s, a)[1])[0] for a in inside(s, attrs)}; assert hashlib.new(h2, value(s, spc)).digest() == value(s, said["2a864886f70d010904"]), "the signed words were changed"
    with tempfile.TemporaryDirectory() as d:
        p = lambda n: os.path.join(d, n); names = {}
        for i, c in enumerate(certs + extra):
            open(p(f"{i}.der"), "wb").write(c); ssl("x509", "-inform", "DER", "-in", p(f"{i}.der"), "-out", p(f"{i}.pem"))
            t = inside(c, inside(c, node(c))[0]); t = t[1:] if t[0][0] == 0xa0 else t
            names[i] = (raw(c, t[2]) + raw(c, t[0]), hashlib.sha1(c).hexdigest())
        me = next(i for i, n in names.items() if n[0] == issuer); open(p("attrs"), "wb").write(b"\x31" + raw(s, attrs)[1:]); open(p("sig"), "wb").write(value(s, who[5]))
        open(p("key"), "w").write(ssl("x509", "-in", p(f"{me}.pem"), "-pubkey", "-noout").stdout); r = ssl("dgst", "-" + h2, "-verify", p("key"), "-signature", p("sig"), p("attrs")); assert "Verified OK" in r.stdout, "wrong signature " + r.stdout + r.stderr
        roots = [i for i, n in names.items() if n[1] in ROOTS]; assert roots, "Microsoft's root certificate is not here; the chain: " + "; ".join(ssl("x509", "-in", p(f"{i}.pem"), "-noout", "-subject", "-issuer").stdout.replace("\n", " ") for i in names)
        i, steps = me, 0 # link by link: the root of 1997 is older than what openssl's own check of a chain accepts
        while names[i][1] not in ROOTS:
            c = (certs + extra)[i]; e = inside(c, node(c)); t = inside(c, e[0]); t = t[1:] if t[0][0] == 0xa0 else t; up = raw(c, t[2]); steps += 1; assert steps < 9, "endless chain"; h3 = SIGNED[value(c, inside(c, e[1])[0]).hex()]; open(p("tbs"), "wb").write(raw(c, e[0])); open(p("csig"), "wb").write(value(c, e[2])[1:])
            for j, x in enumerate(certs + extra):
                xt = inside(x, inside(x, node(x))[0]); xt = xt[1:] if xt[0][0] == 0xa0 else xt
                if j == i or raw(x, xt[4]) != up: continue
                open(p("up"), "w").write(ssl("x509", "-in", p(f"{j}.pem"), "-pubkey", "-noout").stdout)
                if "Verified OK" in ssl("dgst", "-" + h3, "-verify", p("up"), "-signature", p("csig"), p("tbs")).stdout: i = j; break
            else: raise AssertionError("the chain breaks at " + ssl("x509", "-in", p(f"{i}.pem"), "-noout", "-subject").stdout)
        assert b"Microsoft Corporation" in raw((certs + extra)[me], node((certs + extra)[me])), "not Microsoft"
        return ssl("x509", "-in", p(f"{me}.pem"), "-noout", "-subject").stdout.strip()
if __name__ == "__main__":
    bad = 0; here = os.path.dirname(os.path.abspath(__file__)); extra = [open(os.path.join(here, f), "rb").read() for f in sorted(os.listdir(here)) if f.endswith(".der")]
    for f in sys.argv[1:]:
        try: print("signed ", os.path.basename(f), check(f, extra))
        except Exception as e: bad = 1; print("REFUSED", os.path.basename(f), type(e).__name__, e)
    sys.exit(bad)
