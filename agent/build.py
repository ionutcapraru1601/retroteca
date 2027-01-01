"""Compilează ajutorul pentru Windows 95/98 cu uneltele MSVC x86 deja instalate. Rezultatul: crates/core/data/retro.exe"""
import glob, os, struct, subprocess, sys

here = os.path.dirname(os.path.abspath(__file__))
pf = os.environ["ProgramFiles(x86)"]
vc = sorted(glob.glob(pf + r"\Microsoft Visual Studio\*\*\VC\Tools\MSVC\*"))[-1]
kit = pf + r"\Windows Kits\10"
ver = sorted(os.listdir(kit + r"\Include"))[-1]
env = dict(os.environ, INCLUDE=";".join([vc + r"\include"] + [rf"{kit}\Include\{ver}\{d}" for d in ("um", "shared", "ucrt")]),
           LIB=";".join([vc + r"\lib\x86", rf"{kit}\Lib\{ver}\um\x86"]), PATH=vc + r"\bin\Hostx64\x86;" + vc + r"\bin\Hostx64\x64;" + os.environ["PATH"])
tmp, out = os.path.join(here, "..", "target", "agent"), os.path.join(here, "..", "crates", "core", "data", "retro.exe")
os.makedirs(tmp, exist_ok=True)
subprocess.run([vc + r"\bin\Hostx64\x86\cl.exe", "/nologo", "/W3", "/WX", "/wd4996", "/O1", "/GS-", "/Oi-", "/arch:IA32", "/Fo" + tmp + "\\", "/Fe" + tmp + r"\retro.exe", os.path.join(here, "retro.c"),
                "/link", "/NODEFAULTLIB", "/ENTRY:go", "/SUBSYSTEM:WINDOWS", "/SAFESEH:NO", "/DYNAMICBASE:NO", "/NXCOMPAT:NO", "/FIXED", "/MANIFEST:NO", "/EMITPOGOPHASEINFO", "/Brepro",
                "kernel32.lib", "user32.lib", "advapi32.lib"], check=True, env=env)
b = bytearray(open(tmp + r"\retro.exe", "rb").read())
pe = struct.unpack_from("<I", b, 60)[0]
# Windows 95 refuză programe care cer o versiune mai nouă decât 4.0.
for off in (40, 48):
    struct.pack_into("<HH", b, pe + 24 + off, 4, 0)
struct.pack_into("<H", b, pe + 24 + 70, 0)
open(out, "wb").write(b)
print(len(b), "octeți")
