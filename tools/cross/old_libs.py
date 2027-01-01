#!/usr/bin/env python3
"""old_libs.py zig folder: the import libraries of the 32-bit program, with only what Windows 2000 has: a function that came later is missing at the link."""
import os, re, subprocess, sys
zig, to = sys.argv[1:3]; lib = os.path.join(os.path.dirname(os.path.realpath(zig)), "lib/libc/mingw/lib32"); os.makedirs(to, exist_ok=True)
LATER = re.compile(r"XP|Vista|Server|Windows (7|8|10|11)\b|not available in Win32s and WinNT|not available in Win9x and WinNT|not in WinNT|only in Win32s|only in Windows NT 3|not available in Win32s, Windows NT 3.5")
# In the lists that do not tell since when: what is used here, or could be, and came after Windows 2000.
NOT_YET = """SetProcessDpiAwarenessContext SetProcessDPIAware GetDpiForWindow AdjustWindowRectExForDpi SetWindowLongPtrW GetWindowLongPtrW SetCurrentProcessExplicitAppUserModelID SHCreateItemFromParsingName SHGetKnownFolderPath SHOpenFolderAndSelectItems
RegisterRawInputDevices GetRawInputData""".split()
SOCKETS = "accept@12 bind@12 closesocket@4 connect@12 getpeername@12 getsockname@12 getsockopt@20 ioctlsocket@12 listen@8 recv@16 recvfrom@24 select@20 send@16 sendto@24 setsockopt@20 shutdown@8 gethostbyname@4 gethostname@8 htons@4 WSACleanup@0 WSADuplicateSocketW@12 WSAGetLastError@0 WSASetLastError@4 WSARecv@28 WSASend@28 WSASocketW@24 WSAStartup@8 WSAEnumNetworkEvents@12 WSAIoctl@36"
C = "wcslen strncmp memcpy memmove memset memcmp strlen malloc calloc realloc free abort sin cos tan asin acos atan atan2 sinh cosh tanh exp log log10 pow sqrt fmod floor ceil ldexp frexp _hypot"
def write(name, dll, names):
    d = os.path.join(to, name + ".def"); open(d, "w").write(f"LIBRARY {dll}\nEXPORTS\n" + "\n".join(names) + "\n"); subprocess.run([zig, "dlltool", "-k", "-m", "i386", "-d", d, "-l", os.path.join(to, f"lib{name}.a")], check=True)
for n in "kernel32 user32 gdi32 shell32 ole32 oleaut32 advapi32 winmm iphlpapi hid setupapi ntdll userenv comdlg32 winspool".split():
    f = os.path.join(lib, n + ".def"); names, take = [], True
    if not os.path.exists(f): continue
    for l in open(f, errors="replace"):
        if l.startswith("; This is list of symbols"): take = not LATER.search(l) or "2000 SP4 and" in l or "since Windows 2000" in l and "XP" not in l
        l = l.split(";")[0].strip(); m = re.match(r"^([A-Za-z_]\w*@\d+)( DATA)?$", l)
        if m and take and m[1].split("@")[0] not in NOT_YET: names.append(m[1])
    write(n, n + ".dll", dict.fromkeys(names))
write("ws2_32", "ws2_32.dll", SOCKETS.split()); write("msvcrt", "msvcrt.dll", C.split())
