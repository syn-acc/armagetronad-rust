"""Makes good and bad packages for the test bad_packages_are_refused.

usage: packages.py <empty folder>, then RCL_PACKAGES=<folder> cargo test packages
"""
import json, os, random, struct, sys, zipfile, zlib

folder = sys.argv[1]
os.makedirs(folder, exist_ok=True)
base = dict(id="sample", name="Sample", version="1.0.0", api=2, author="a", licence="MIT", summary="s")
cases = []


def save(name, data, want):
    path = os.path.join(folder, name + ".rclp")
    with open(path, "wb") as f:
        f.write(data)
    cases.append((name, want))


def pack(name, want, files=None, manifest=None, method=zipfile.ZIP_DEFLATED, change=None, **keys):
    m = dict(base, **keys) if manifest is None else manifest
    path = os.path.join(folder, "tmp.zip")
    with zipfile.ZipFile(path, "w", method) as z:
        z.writestr("plugin.json", json.dumps({k: v for k, v in m.items() if v is not None}))
        for n, d in (files if files is not None else [("main.lua", "x = 1")]):
            z.writestr(zipfile.ZipInfo(n), d, compress_type=method)
    data = bytearray(open(path, "rb").read())
    os.remove(path)
    if change:
        data = change(data) or data
    save(name, bytes(data), want)


def field(sig, offset, fmt, value):
    def f(data):
        at = data.rfind(sig)
        struct.pack_into(fmt, data, at + offset, value)
    return f


pack("good", "ok")
pack("good-stored", "ok", method=zipfile.ZIP_STORED)
pack("good-folder", "ok", [("main.lua", "x = 1"), ("a/", ""), ("a/b.txt", "x")])


def png(w=2, h=2, depth=8, kind=2, laced=0, data=None):
    part = lambda k, d: struct.pack(">I", len(d)) + k + d + struct.pack(">I", zlib.crc32(k + d))
    if data is None:
        data = zlib.compress((b"\0" + b"\x7f" * (w * 3)) * h)
    return b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", w, h, depth, kind, 0, 0, laced)) + part(b"IDAT", data) + part(b"IEND", b"")


def wav(rate=22050, bits=16, channels=1, size=100, tag=1):
    return b"RIFF\0\0\0\0WAVEfmt " + struct.pack("<IHHIIHH", 16, tag, channels, rate, 0, 0, bits) + b"data" + struct.pack("<I", size) + b"\1" * min(size, 5000000)


pack("good-data", "ok", [("textures/floor.png", png()), ("sound/engine.wav", wav()), ("style.json", '{"mouse": true, "text": "#aabbcc"}'), ("language.txt", "a b")])
pack("good-all", "ok", permissions=["hud", "web"], hosts=["example.com"], needs=["other 1.0.0"], actions=[dict(id="go", name="Go")])
for n, f in dict(size=png(3000, 1), nothing=png(0, 1), deep=png(depth=16), laced=png(laced=1), short=png(data=zlib.compress(b"\0" * 5)),
                 long=png(data=zlib.compress(b"\0" * 5000)), broken=png(data=b"xxxxxx"), kind=png(kind=5), filter=png(data=zlib.compress(b"\7" * 14)), palette=png(4, 1, 8, 3, 0, zlib.compress(b"\0\1\2\3\4")),
                 text=b"hello", cut=png()[:40], length=png()[:33] + b"\xff\xff\xff\xffIDAT").items():
    pack("png-" + n, "a.png", [("a.png", f)])
pack("png-total", "too large together", [("%d.png" % i, png(2048, 2048)) for i in range(9)])
for n, f in dict(text=b"hello", fast=wav(96000), bits=wav(bits=24), many=wav(channels=6), form=wav(tag=3), long=wav(8000, 8, 1, 1500000), none=wav()[:20]).items():
    pack("wav-" + n, "a.wav", [("a.wav", f)])
pack("wav-lies", "ok", [("a.wav", wav(size=0xFFFFFFF0)[:200])])
for n, f in dict(text="hello", colour='{"text": "red"}', name='{"font": "#aabbcc"}', kind='[]').items():
    pack("style-" + n, "style.json", [("presets/a/style.json", f)])
save("empty", b"", "damaged")
save("text", b"hello" * 100, "damaged")
for n in ["../up.txt", "/abs.txt", "a/../../up.txt", "c:x.txt", "a//b", ".hidden", "a/end.", "CON", "nul.txt",
          "a/com1.png", "x" * 101, "sp ace", "n\u00e4me", "a:stream", "..", "."]:
    pack("name%d" % len(cases), "file name", [("main.lua", "x = 1"), (n, "x")])
# zipfile would write this one with a slash
pack("backslash", "file name", [("main.lua", "x = 1"), ("a@b.txt", "x")], change=lambda d: d.replace(b"a@b.txt", b"a\\b.txt"))
pack("same-name", "file name", [("main.lua", "x = 1"), ("A.txt", "x"), ("a.txt", "y")])
pack("many", "512 files", [("main.lua", "x = 1")] + [("f%d" % i, "") for i in range(512)])
pack("bomb", "32 MB", [("main.lua", "x = 1"), ("big", b"\0" * 33000000)])
pack("bomb-lies", "damaged", [("main.lua", "x = 1"), ("big", b"\0" * 33000000)], change=field(b"PK\1\2", 24, "<I", 1000))
pack("large", "8 MB", [("main.lua", "x = 1"), ("big", random.Random(1).randbytes(8000000))])
pack("crc", "damaged", change=field(b"PK\1\2", 16, "<I", 1))
pack("encrypted", "packed in a way", change=field(b"PK\1\2", 8, "<H", 1))
pack("method", "packed in a way", method=zipfile.ZIP_LZMA)
pack("offset", "damaged", change=field(b"PK\1\2", 42, "<I", 0xFFFFFFFF))
pack("size", "damaged", change=field(b"PK\1\2", 20, "<I", 0x7FFFFFFF))
pack("dir-offset", "damaged", change=field(b"PK\5\6", 16, "<I", 0xFFFFFFF0))
pack("name-length", "damaged", change=field(b"PK\1\2", 28, "<H", 0xFFFF))
pack("no-manifest-keys", "id", manifest={})
pack("id", "id", id="other")
pack("id-case", "id", id="Sample")
pack("api", "another version", api=1)
pack("version", "three plain", version="1.0")
pack("author", "author", author=None)
pack("line", "name", manifest=dict(base, name="a\nb"))
pack("permission", "permission", permissions=["files"])
pack("permissions", "permissions", permissions="hud")
pack("no-hosts", "go together", permissions=["web"])
pack("only-hosts", "go together", hosts=["example.com"])
for h in ["127.0.0.1", "example.com/x", "*.example.com", "example.com:80", "a@example.com"]:
    pack("host%d" % len(cases), "hosts", permissions=["web"], hosts=[h])
pack("needs", "needs", needs=["../x"])
pack("needs-itself", "needs", needs=["sample"])
pack("action", "actions", actions=[dict(id="A B", name="x")])
pack("no-script", "main.lua", files=[], permissions=["hud"])
pack("long-script", "main.lua", files=[("main.lua", " " * 256001)])
for i, line in enumerate([b"include mine.txt", b" \t include mine.txt", b'"include" mine.txt', b'"" include mine.txt', b"incl\\ude mine.txt",
                          b"\\include mine.txt", b"include\0 mine.txt", b"include", b"\v\finclude\vmine.txt", b"'include' mine.txt", b'in"clu"de mine.txt']):
    pack("lang-include%d" % i, "language.txt", [("language.txt", b"a b\n" + line + b"\n")])
good = open(os.path.join(folder, "good.rclp"), "rb").read()
for cut in range(0, len(good), 7):
    save("cut%d" % cut, good[:cut], "damaged")
# anything may come of random damage but a crash
rnd = random.Random(2)
for i in range(300):
    d = bytearray(good)
    for _ in range(rnd.randint(1, 6)):
        d[rnd.randrange(len(d))] = rnd.randrange(256)
    save("noise%d" % i, bytes(d), None)

with open(os.path.join(folder, "cases.txt"), "w", newline="\n") as f:
    f.write("".join("%s\t%s\n" % (name, want or "any") for name, want in cases))
print(len(cases), "packages")
