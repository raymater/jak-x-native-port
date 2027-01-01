#!/usr/bin/env python3
"""bundle.py program logo.png version to.zip [other files…]: the installer as macOS wants it, with the other files in its Contents/Resources, an application in an archive that keeps what may be run."""
import struct, subprocess, sys, zipfile
program, logo, version, to, *more = sys.argv[1:]; name = "Installer Jak X"; body = b""
for kind, size in [(b"icp4", 16), (b"ic11", 32), (b"icp5", 32), (b"ic12", 64), (b"ic07", 128), (b"ic13", 256), (b"ic08", 256), (b"ic14", 512), (b"ic09", 512)]:
    p = subprocess.run(["ffmpeg", "-v", "error", "-i", logo, "-vf", f"format=rgba,scale={size}:{size}:force_original_aspect_ratio=decrease:flags=lanczos,pad={size}:{size}:-1:-1:color=0x00000000", "-frames:v", "1", "-f", "image2pipe", "-c:v", "png", "-"], capture_output=True, check=True).stdout
    body += kind + struct.pack(">I", len(p) + 8) + p
texts = {"CFBundlePackageType": "APPL", "CFBundleInfoDictionaryVersion": "6.0", "CFBundleIdentifier": "org.jakx.installer", "CFBundleName": name, "CFBundleDisplayName": name, "CFBundleExecutable": name, "CFBundleIconFile": "jakx", "CFBundleShortVersionString": version, "CFBundleVersion": version, "LSMinimumSystemVersion": "13.0", "NSRemovableVolumesUsageDescription": "Jak X is installed from your own game disc."}
plist = '<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">\n<plist version="1.0">\n<dict>\n' + "".join(f"\t<key>{k}</key>\n\t<string>{v}</string>\n" for k, v in texts.items()) + "\t<key>NSHighResolutionCapable</key>\n\t<true/>\n</dict>\n</plist>\n"
with zipfile.ZipFile(to, "w", zipfile.ZIP_DEFLATED) as z:
    def put(path, data, run=False): i = zipfile.ZipInfo(path, (2026, 12, 30, 12, 0, 0)); i.create_system = 3; i.external_attr = (0o100755 if run else 0o100644) << 16; i.compress_type = zipfile.ZIP_DEFLATED; z.writestr(i, data)
    at = f"{name}.app/Contents/"; put(at + "Info.plist", plist); put(at + "PkgInfo", "APPL????"); put(at + "Resources/jakx.icns", b"icns" + struct.pack(">I", len(body) + 8) + body); put(at + "MacOS/" + name, open(program, "rb").read(), True)
    for m in more: put(at + "Resources/" + m.rsplit("/", 1)[-1], open(m, "rb").read())
