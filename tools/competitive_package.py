"""Package a clean, committed competitive preview with its matching source.

python tools/competitive_package.py target/release/rcl.exe
The script never reads an existing user.cfg or stored account data.
"""
from pathlib import Path
import argparse
import datetime
import hashlib
import json
import subprocess
import sys
import zipfile
import plugin

root=Path(__file__).resolve().parents[1]
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument("exe",type=Path)
args=parser.parse_args()
if subprocess.check_output(["git","status","--porcelain"],cwd=root):
    raise SystemExit("Commit the reviewed source before packaging")
subprocess.run([sys.executable,str(root/"tools/build_competitive_ui.py"),"--check"],check=True)
revision=subprocess.check_output(["git","rev-parse","HEAD"],cwd=root,text=True).strip()
output=root/"dist"
output.mkdir(exist_ok=True)
plugin.pack(root/"plugins/modern-ui")
packed=root/"plugins/modern-ui.rclp"
package=output/"modern-ui.rclp"
package.write_bytes(packed.read_bytes())
packed.unlink()
source=output/"competitive-ui-source.zip"
subprocess.run(["git","archive","--format=zip",f"--output={source}",revision],cwd=root,check=True)
exe=args.exe.read_bytes()
manifest={"revision":revision,"reference":"8a573fb04c905761c93d4f35ca70fadcbcff2303","plugin_api":3,
          "built_at":datetime.datetime.now(datetime.timezone.utc).isoformat(),
          "rcl.exe_sha256":hashlib.sha256(exe).hexdigest(),"modern-ui.rclp_sha256":hashlib.sha256(package.read_bytes()).hexdigest()}
readme="""retrocycles competitive - Rust plugin preview

Extract this archive into a NEW folder and run Launch.cmd.
The included API 3 executable is required. The original API 2 executable cannot
run this version of the plugin. Existing API 2 plugins remain compatible.

The preview starts with the competitive plugin enabled and a clean local profile.
Keep your existing installations and user.cfg. Settings > plugins disables it.
For manual installation, copy plugins/modern-ui.rclp beside the companion
executable in its plugins folder, then enable it through Plugins.

Source, build instructions, validation and known differences are in source.zip:
plugins/modern-ui/README.md and docs/competitive-ui-validation.md.
The original C++ Steam import wizard and animated executable icon are not ported;
font rasterization and engine/camera simulation are not pixel/behaviour parity.
Native Windows audio, input and account approval still require acceptance testing.

This is a local review build, not an upstream release. BUILD.json identifies it.
GPL-2.0-or-later; licences and attribution are in COPYING, CREDITS.md and the plugin.
"""
archive=output/"retrocycles-competitive-rust-preview.zip"
with zipfile.ZipFile(archive,"w",zipfile.ZIP_DEFLATED) as z:
    for name,data in {"rcl.exe":exe,"plugins/modern-ui.rclp":package.read_bytes(),
        "source.zip":source.read_bytes(),"README.txt":readme.encode(),
        "Launch.cmd":b'@echo off\r\ncd /d "%~dp0"\r\nstart "" "%~dp0rcl.exe"\r\n',
        "user.cfg":b'RCL_PLUGINS_ON modern-ui\nKEYS_IMPORTED 1\nCAMERA_IMPORTED 1\nFULLSCREEN 0\nWINDOW_SIZE 1280x720\nMAX_FPS 120\n',
        "BUILD.json":(json.dumps(manifest,indent=2)+"\n").encode(),
        "COPYING":(root/"COPYING").read_bytes(),"CREDITS.md":(root/"CREDITS.md").read_bytes()}.items():
        z.writestr(name,data)
(output/"competitive-build.json").write_text(json.dumps(manifest,indent=2)+"\n")
print(archive)
