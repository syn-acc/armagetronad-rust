"""Import the approved competitive UI assets without reinterpreting their design.

python tools/competitive_assets.py /path/to/retrocycles
The source must be the pinned competitive-client revision, never the older RCL client.
"""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import wave

REVISION = "8a573fb04c905761c93d4f35ca70fadcbcff2303"
ROOT = Path(__file__).resolve().parents[1]
DEST = ROOT / "plugins/modern-ui"


def import_assets(source):
    revision = subprocess.check_output(["git", "-C", str(source), "rev-parse", "HEAD"], text=True).strip()
    if revision != REVISION:
        raise SystemExit(f"Expected competitive client {REVISION}; got {revision}")
    manifest = {"repository": "https://github.com/jamie-legg/retrocycles-rcl-client", "revision": revision, "files": {}}

    def copy(src, dst):
        target = DEST / dst
        target.parent.mkdir(parents=True, exist_ok=True)
        data = (source / src).read_bytes()
        target.write_bytes(data)
        manifest["files"][dst] = {"source": src, "sha256": hashlib.sha256(data).hexdigest()}

    for dest, src in {"engine": "cyclrun", "turn": "turn", "spark": "scrape", "menu_move": "focus", "menu_choose": "activate", "hitmarker": "hitmarker"}.items():
        copy(f"native/classic-ui/audio/{src}.wav", f"sound/{dest}.wav")
    copy("native/light/assets/fonts/Manrope-Text.ttf", "fonts/manrope.ttf")
    copy("native/classic-ui/replay/leaderboard-replay-v1.json", "data/replay.json")
    copy("src/tron/gClassicKillPatterns.h", "data/kill-patterns.h")
    copy("native/classic-ui/replay/provenance.json", "data/replay-origin.json")
    copy("native/classic-ui/presets/sources.json", "data/preset-origins.json")
    copy("native/classic-ui/audio/hitmarker.source.json", "data/hitmarker-origin.json")
    for group, names in {"camera": ["legacy", "balanced", "elevated", "fixed", "adaptive"], "wall": ["legacy", "glass", "smooth", "neon"]}.items():
        for name in names:
            copy(f"native/classic-ui/presets/{group}-previews/{name}.png", f"images/{group}-{name}.png")
    for name, owner in {"legacy": "original", "glass": "ellis", "smooth": "koala"}.items():
        copy(f"native/classic-ui/presets/wall-textures/{owner}/dir_wall.png", f"presets/wall.{name}/textures/dir_wall.png")
    for name in ("bronze", "silver", "gold", "platinum", "amethyst", "diamond", "master", "grandmaster", "legend", "account"):
        copy(f"native/classic-ui/personal/ranks/{name}.png", f"images/{name}.png")
    for group in ("flags", "medals"):
        for path in sorted((source / f"native/classic-ui/personal/ranks/{group}").glob("*.png")):
            copy(str(path.relative_to(source)), f"images/{group}/{path.name}")
    copy("native/classic-ui/personal/ranks/flags/LICENSE", "data/flags-LICENSE.txt")
    copy("native/classic-ui/personal/ranks/detail-provenance.json", "data/personal-origin.json")
    copy("native/classic-ui/personal/ranks/provenance.json", "data/ranks-origin.json")
    # Modern deaths are one global hitmarker per observed death, not a spatial crash.
    # This silent override suppresses only the spatial crash voice.
    with wave.open(str(DEST / "sound/explosion.wav"), "wb") as f:
        f.setparams((1, 2, 22050, 0, "NONE", "not compressed"))
        f.writeframes(b"\0\0" * 32)
    for obsolete in ("arena.pale", "arena.night"):
        path = DEST / "presets" / obsolete
        if path.is_dir():
            shutil.rmtree(path)
    (DEST / "ASSETS.json").write_text(json.dumps(manifest, indent=2) + "\n")
    (DEST / "textures/font_s.png").unlink(missing_ok=True)  # Native console keeps the stock small font.
    make_font(DEST / "fonts/manrope.ttf")


def make_font(path):
    """Manrope Medium at the reference's 0.8 em height, with real advances.

    Tall cells leave room for accents, descenders and mipmap gutters. Metrics
    preserve the original em size and baseline despite the extra atlas space.
    """
    from PIL import Image, ImageDraw, ImageFont
    cell, height, em, padding, top = 128, 256, 102, 12, 32
    font = ImageFont.truetype(str(path), em)
    metrics = {"cell_aspect": .5, "width": 2048, "height": 2048,
               "height_scale": 2, "top_offset": top / cell, "glyphs": []}
    for first, name in [(0, "font"), (128, "font_extra")]:
        sheet = Image.new("RGBA", (2048, 2048), (255, 255, 255, 0))
        for i in range(128):
            code = first + i
            if code >= 32 and not 127 <= code < 160:
                bounds = font.getbbox(chr(code))
                assert padding + bounds[0] >= 4 and padding + bounds[2] <= cell - 4
                assert top + bounds[1] >= 16 and top + bounds[3] <= height - 16
                glyph = Image.new("RGBA", (cell, height), (255, 255, 255, 0))
                ImageDraw.Draw(glyph).text((padding, top), chr(code), font=font, fill="white")
                sheet.paste(glyph, (i % 16 * cell, i // 16 * height))
            metrics["glyphs"].append([padding / cell * 2, font.getlength(chr(code)) / cell * 2])
        sheet.save(DEST / f"textures/{name}.png")
    # Fixed-width tables retain the existing fallback atlas.
    (DEST / "font.json").write_text(json.dumps(metrics, separators=(",", ":")) + "\n")


if __name__ == "__main__":
    import_assets(Path(sys.argv[1]).resolve())
