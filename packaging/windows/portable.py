"""Pack the built program as a portable zip: python tools/make-portable.py out.zip"""

import sys
import zipfile

NOTE = """MediaBot portable

This file switches on portable mode: settings and history are kept in the "data" folder beside mediabot.exe.
Delete this file and MediaBot uses your Windows profile instead.
API keys are kept in Windows Credential Manager, so enter them once on each computer.

Ez a fájl kapcsolja be a hordozható módot: a beállítások és az előzmények a mediabot.exe melletti "data" mappába kerülnek.
Az API-kulcsokat a Windows hitelesítőadat-kezelője tárolja, ezért minden gépen egyszer meg kell adni őket.
"""

with zipfile.ZipFile(sys.argv[1], "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    z.write("target/release/mediabot.exe", "MediaBot/mediabot.exe")
    z.write("LICENSE", "MediaBot/LICENSE.txt")
    z.writestr("MediaBot/portable.txt", NOTE.replace("\n", "\r\n").encode("utf-8-sig"))
print(sys.argv[1])
