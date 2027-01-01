# Microsoft's files for old Windows
Put here, if you have it, Microsoft's DirectX 9.0c setup: `tools/build-installers.sh` adds it to the installer for old Windows, after checking that Microsoft's signature is good (`tools/cross/signed.py`; nothing is started). Without it the installer is built all the same.

| File | For | Size | SHA-256 |
|---|---|---|---|
| `directx_feb2010_redist.exe` | DirectX 9.0c, Windows 2000 and XP | 109 MB | `f6d191e89a963d7cca34f169d30f49eab99c1ed3bb92da73ec43617caaa1e93f` |

February 2010 is the last version that accepts Windows 2000.

**Windows 2000 Service Pack 4** is not distributed with this port. Whoever needs it can put Microsoft's file (`W2KSP4_EN.EXE`, `W2KSP4_FR.EXE`…) in a folder named `Microsoft` beside the installer, which will then offer to run it.

These files belong to Microsoft and are never in this repository.
