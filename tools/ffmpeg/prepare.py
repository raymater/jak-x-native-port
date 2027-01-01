# prepare.py linux.tar.xz windows.zip mac.zip: keeps only ffmpeg from each build, and packs it into linux.jak, windows.jak and mac.jak, which the installers carry ("-" instead of an archive: leave it alone)
# (see src/installer/ffmpeg.rs). A file whose checksum is not the one written here is refused. Run it with "python3 -I".
import hashlib, os, struct, sys, tarfile, zipfile, zlib
from concurrent.futures import ProcessPoolExecutor
SUMS = ["ccf33a202987e869a76ae369baf12e5d98d4f585086f460f8980ce51e51e9943", "ba936c68e91db64e31774f1f01d91d205dbeb9f9832efd32d587ff6d71af009c", "9962f7b3c01af9ac89673c91df9ef998343a280ac0857c295e2d2a301820598a"]
PART = 4 << 20
def packed(b): z = zlib.compressobj(9, zlib.DEFLATED, -15, 9); return z.compress(b) + z.flush()
def main():
    here = os.path.dirname(os.path.abspath(sys.argv[0]))
    for archive, wanted, name, out in zip(sys.argv[1:4], SUMS, ["/bin/ffmpeg", "/bin/ffmpeg.exe", "ffmpeg"], ["linux.jak", "windows.jak", "mac.jak"]):
        if archive == "-": continue
        with open(archive, "rb") as f: assert hashlib.file_digest(f, "sha256").hexdigest() == wanted, archive + " : unknown checksum"
        if archive.endswith(".zip"):
            z = zipfile.ZipFile(archive); read = lambda end: z.read(next(n for n in z.namelist() if n.endswith(end)))
        else:
            t = tarfile.open(archive); all = t.getmembers(); read = lambda end: t.extractfile(next(m for m in all if m.name.endswith(end) and m.isfile())).read()
        d = read(name)
        if out != "mac.jak": open(os.path.join(here, "LICENSE.txt"), "wb").write(read("/LICENSE.txt"))  # the same licence holds for the Mac build, whose archive does not contain it
        with ProcessPoolExecutor(6) as e, open(os.path.join(here, out), "wb") as o:  # its length and its checksum, then each part: its length packed, its length, the part
            o.write(struct.pack("<QI", len(d), zlib.crc32(d)))
            for raw, p in zip(range(0, len(d), PART), e.map(packed, (d[i:i + PART] for i in range(0, len(d), PART)))): o.write(struct.pack("<II", len(p), min(PART, len(d) - raw))); o.write(p)
            print(out, len(d), "->", o.tell())
if __name__ == "__main__": main()
