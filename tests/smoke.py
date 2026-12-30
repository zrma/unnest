"""표준 라이브러리만 사용해 실제 CLI와 여러 문자셋의 ZIP을 검사한다."""
import base64
import gzip
import io
import os
import tarfile
import stat
import struct
import errno
import pty
import select
import signal
import termios
import time
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

from volumes import RAR_PARTS
from encrypted import ARCHIVES, SAMPLE_INPUT

EXE = Path(sys.argv.pop(1)).resolve()


def write_zip(path, names, method=zipfile.ZIP_DEFLATED):
    with zipfile.ZipFile(path, "w", method) as archive:
        for name in names:
            archive.writestr(name, b"" if name.endswith("/") else b"sample")


def legacy(path, name, codec):
    raw = name.encode(codec)
    ascii_name = "q" * len(raw)
    write_zip(path, [ascii_name])
    data = path.read_bytes()
    assert data.count(ascii_name.encode()) == 2
    path.write_bytes(data.replace(ascii_name.encode(), raw))


# sevenz-rust2 0.30.0과 rars 0.13.6으로 만든 합성 Solid 압축 파일.
# Top 아래 한글.txt, second(각각 sample 500회), 빈 파일 empty를 담는다.
SOLID = {
    "seven.7Z": (
        "N3q8ryccAAToSGyTlAAAAAAAAAAnAAAAAAAAAFQaZvLgF28AJ10AOZhJ/u/k855tJA9kPLEiQKeNgQio"
        "FPmO/+9/2j892MnHWNCkbfGbAAAAgTMHrg/Q8f/SMIm1Wr4Wb7R4tMA+5YxfgSp+WYld9qFAEqOKv6mv"
        "OxiSnIDJ7fI1Dl7or9vKYm483TDWwTmFWJGKpMSKwW66rrdKeGkYu5JgU6wFaZtoFVaEvSAI3YcZUKAA"
        "FwYvAQllCgGb1Yd7AAcLAQABIwMBAQVdAACAAAyAhAoBHVrI+gAA"
    ),
    "rar5.rar": (
        "UmFyIRoHAQDc3l41AwEABL8B2mwRAwYcBBwAwO08jQAABFJBUlNyYXJzLzAuMTMuNgptYXJrZXItc2No"
        "ZW1hPTEK2O3tTh0CAhcEuBcgIg6rW4ADAA5Ub3Av7ZWc6riALnR4dMCOFCRC/DKrODmoIN/k3h2HWzq6"
        "M2GAwAZexxkCAg4EuBcgIg6rW8ADAApUb3Avc2Vjb25kx5YLMv4xn9/D7a4mztvRtDPNFgICAAQAIAAA"
        "AABAAAlUb3AvZW1wdHkZsjo1AwUAAA=="
    ),
    "rar4.RAR": (
        "UmFyIRoHADvQcwgADQAAAAAAAADAdXoAwCQAHAAAABwAAAAAwO08jQAAAAAdMAQAAAAAAFJBUlNyYXJz"
        "LzAuMTMuNgptYXJrZXItc2NoZW1hPTEK2MV0IIAuABMAAAC4CwAAACIOq1sAAAAAHTMOACAAAABUb3Av"
        "7ZWc6riALnR4dKcYcuyi/lrVxbzCAFi7nkaj0gBSz3QwgCoACQAAALgLAAAAIg6rWwAAAAAdMwoAIAAA"
        "AFRvcC9zZWNvbmSHt5Y0k6agAACSbHQwgCkADwAAAAAAAAAAAAAAAAAAAAAdMwkAIAAAAFRvcC9lbXB0"
        "eQBAAAAAAAAAAAB/+ttqEsQ9ewBABwA="
    ),
}


class Cli(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.root = Path(d.name) / "테스트 中文 日本語"
        self.root.mkdir()

    def cli(self, *args, code=0, data=b""):
        # 외부 압축 도구가 전혀 없는 환경에서도 동작해야 한다.
        p = subprocess.run([EXE, *args], cwd=self.root, capture_output=True, timeout=60, input=data,
                           env={**os.environ, "PATH": ""})
        log = (p.stdout + p.stderr).decode()
        self.assertEqual(p.returncode, code, log)
        self.assertFalse(list(self.root.glob(".unnest-tmp-*")))
        return log

    def chunks(self, name, data, size=15):
        parts = []
        for i in range(0, len(data), size):
            path = self.root / f"{name}.{len(parts)+1:03}"
            path.write_bytes(data[i:i+size])
            parts.append(path)
        return parts

    def test_split_batch(self):
        for name, data in RAR_PARTS.items():
            (self.root / name).write_bytes(data)
        for name in ("aes.zip", "seven-headers.7z"):
            self.chunks(name, ARCHIVES[name])
        log = self.cli("--dry-run", "--password-stdin", data=SAMPLE_INPUT)
        self.assertIn("미리보기 4건", log)
        self.assertFalse((self.root / "new").exists())
        self.cli("new.part03.rar", "--password-stdin", data=b"invalid", code=1)
        self.assertFalse((self.root / "new").exists())
        log = self.cli("--password-stdin", data=SAMPLE_INPUT)
        self.assertIn("완료 4건", log)
        for name in ("aes", "seven-headers", "old", "new"):
            folder = self.root / name
            rar = name in ("old", "new")
            self.assertEqual((folder / "한글.txt").read_bytes(), b"sample" * (160 if rar else 10))
            if rar:
                self.assertEqual((folder / "last").read_bytes(), b"tail")
        self.assertIn("건너뜀 4건", self.cli())

    def test_split_damage(self):
        self.split_zip("broken")
        path = self.root / "broken.zip"
        damaged = path.read_bytes().replace(b"sample", b"broken")
        path.write_bytes(damaged)
        self.cli("broken.z01", code=1)
        self.assertFalse((self.root / "broken").exists())
        self.assertEqual(path.read_bytes(), damaged)
        for name, data in RAR_PARTS.items():
            if name.startswith("new."):
                (self.root / name).write_bytes(data)
        (self.root / "new.part03.rar").write_bytes(RAR_PARTS["new.part02.rar"])
        self.cli("new.part01.rar", "--password-stdin", data=SAMPLE_INPUT, code=1)
        self.assertFalse((self.root / "new").exists())

    def test_split_missing(self):
        parts = self.chunks("a.zip", ARCHIVES["aes.zip"])
        for path in (parts[0], parts[2], parts[-1]):
            data = path.read_bytes()
            path.unlink()
            self.cli(parts[1], "--password-stdin", data=SAMPLE_INPUT, code=1)
            self.assertFalse((self.root / "a").exists())
            path.write_bytes(data)
        (self.root / "a.zip.0002").write_bytes(b"duplicate")
        self.cli(parts[0], code=1)
        for name, data in RAR_PARTS.items():
            if name.startswith("old.") and name != "old.r01":
                (self.root / name).write_bytes(data)
        self.cli("old.r00", code=1)
        self.assertFalse((self.root / "old").exists())

    def test_split_streams(self):
        buf = io.BytesIO()
        with tarfile.open(fileobj=buf, mode="w") as archive:
            item = tarfile.TarInfo("top/file")
            item.size = 3
            archive.addfile(item, io.BytesIO(b"abc"))
        self.chunks("t.tar", buf.getvalue(), 701)
        parts = self.chunks("compressed.tar.gz", gzip.compress(buf.getvalue()))
        self.chunks("file.txt.gz", gzip.compress(b"abc"))
        self.cli(parts[1])
        self.assertIn("완료 2건", self.cli())
        for name in ("compressed/file", "t/file", "file.txt"):
            self.assertEqual((self.root / name).read_bytes(), b"abc")

    def split_zip(self, name, large=False):
        # 두 번째 로컬 헤더부터 새 디스크에 저장한다.
        buf = io.BytesIO()
        write_zip(buf, ["top/a", "top/b"], zipfile.ZIP_STORED)
        b = bytearray(buf.getvalue())
        cut = b.index(b"PK\x03\x04", 1)
        cd = b.index(b"PK\x01\x02")
        second = b.index(b"PK\x01\x02", cd + 4)
        struct.pack_into("<H", b, second + 34, 1)
        struct.pack_into("<I", b, second + 42, 0)
        struct.pack_into("<HH", b, len(b)-18, 1, 1)
        struct.pack_into("<I", b, len(b)-6, cd-cut)
        first = self.root / (name + ".z01")
        first.write_bytes(b[:cut])
        if large:
            # 희소 파일로 4 GiB 경계를 넘겨도 실제 본문은 작다.
            size = 2**32 - 2
            struct.pack_into("<II", b, 18, size, size)
            struct.pack_into("<II", b, cd + 20, size, size)
            with first.open("wb") as f:
                f.write(b[:cut])
                f.truncate(cut - len(b"sample") + size)
            pos = len(b)-22
            b[pos:pos] = struct.pack("<4sQHHIIQQQQ4sIQI", b"PK\x06\x06", 44, 45, 45,
                                     1, 1, 2, 2, pos-cd, cd-cut, b"PK\x06\x07", 1, pos-cut, 2)
        (self.root / (name + ".zip")).write_bytes(b[cut:])

    def test_split_zip(self):
        self.split_zip("normal")
        self.split_zip("large", True)
        self.cli("normal.zip")
        self.assertIn("large/b", self.cli("large.z01", "--dry-run"))
        for f in ("a", "b"):
            self.assertEqual((self.root / "normal" / f).read_bytes(), b"sample")

    def test_split_zip_reject(self):
        self.split_zip("bad")
        final = self.root / "bad.zip"
        b = bytearray(final.read_bytes())
        final.unlink()
        self.cli("bad.z01", code=1)
        b[b.index(b"PK\x01\x02")+34] = 7
        final.write_bytes(b)
        self.cli("bad.zip", code=1)
        self.assertFalse((self.root / "bad").exists())

    def test_password_batch(self):
        for name, data in ARCHIVES.items():
            (self.root / name).write_bytes(data)
        log = self.cli("--password-stdin", data=SAMPLE_INPUT + b"\r\n")
        self.assertIn(f"완료 {len(ARCHIVES)}건", log)
        self.assertNotIn(SAMPLE_INPUT.decode(), log)
        for name, data in ARCHIVES.items():
            archive = self.root / name
            self.assertEqual(archive.read_bytes(), data)
            out = archive.with_suffix("")
            self.assertEqual((out / "한글.txt").read_bytes(), b"sample" * 10)
            if name.endswith(".zip"):
                self.assertEqual((out / "plain").read_bytes(), b"visible")
        self.assertIn(f"건너뜀 {len(ARCHIVES)}건", self.cli())

    def test_password_failure(self):
        for name, data in ARCHIVES.items():
            (self.root / name).write_bytes(data)
        write_zip(self.root / "z-plain.zip", ["public"])
        log = self.cli("--password-stdin", data=b"wrong-fixture\n", code=1)
        self.assertNotIn("wrong-fixture", log)
        self.assertIn(f"실패 {len(ARCHIVES)}건", log)
        for name, data in ARCHIVES.items():
            z = self.root / name
            self.assertFalse(z.with_suffix("").exists())
            self.assertEqual(z.read_bytes(), data)
        self.assertTrue((self.root / "z-plain/public").is_file())

    def test_password_preview(self):
        for name, data in ARCHIVES.items():
            z = self.root / name
            z.write_bytes(data)
            if "-headers." in name:
                self.assertIn("암호", self.cli(name, "-n", code=1))
                log = self.cli(name, "-n", "--password-stdin", data=SAMPLE_INPUT)
            else:
                log = self.cli(name, "-n")
            self.assertIn("한글.txt", log)
            self.assertIn("암호화", log)
            self.assertFalse(z.with_suffix("").exists())

    def test_password_missing(self):
        (self.root / "aes.zip").write_bytes(ARCHIVES["aes.zip"])
        self.assertIn("--password-stdin", self.cli(code=1))
        for data in (b"", b"\n", b"a" * 4100, b"\xff"):
            self.cli("--password-stdin", code=1, data=data)
        self.cli("--password-stdin", "--same-password", code=2)
        self.assertFalse((self.root / "aes").exists())

    def test_hidden_prompt(self):
        # 실제 제어 터미널에서 에코가 꺼진 뒤에만 합성 입력을 보낸다.
        for name in ("legacy.zip", "aes.zip"):
            (self.root / name).write_bytes(ARCHIVES[name])
        pid, fd = pty.fork()
        if pid == 0:
            os.chdir(self.root)
            os.execv(EXE, [str(EXE), "--same-password"])
        output = bytearray()
        sent = False
        deadline = time.monotonic() + 30
        try:
            while time.monotonic() < deadline:
                if not sent and b"> " in output and not termios.tcgetattr(fd)[3] & termios.ECHO:
                    os.write(fd, SAMPLE_INPUT + b"\n")
                    sent = True
                if not select.select([fd], [], [], 0.05)[0]:
                    continue
                try:
                    chunk = os.read(fd, 4096)
                except OSError as error:
                    if error.errno != errno.EIO:
                        raise
                    break
                if not chunk:
                    break
                output.extend(chunk)
            else:
                self.fail("암호 입력 시간 초과")
        finally:
            os.close(fd)
            if time.monotonic() >= deadline:
                os.kill(pid, signal.SIGKILL)
            _, status = os.waitpid(pid, 0)
        self.assertTrue(sent)
        self.assertEqual(status, 0)
        self.assertEqual(output.count("압축 암호".encode()), 1)
        self.assertNotIn(SAMPLE_INPUT, bytes(output))
        for stem in ("legacy", "aes"):
            self.assertEqual((self.root / stem / "한글.txt").read_bytes(), b"sample" * 10)

    def test_update_command(self):
        version = self.cli("--version").split()[1]
        self.assertIn("--version", self.cli("update", "--help"))
        self.assertIn("새 버전이 없습니다", self.cli("update", "--version", "v" + version))
        self.cli("update", "--version", "v0.0.0", code=1)
        self.cli("update", "--version", "../bad", code=2)
        self.assertFalse(list(self.root.iterdir()))
        sub = self.root / "update"
        sub.mkdir()
        write_zip(sub / "file.zip", ["abc"])
        self.cli("./update")
        self.assertEqual((sub / "file/abc").read_bytes(), b"sample")

    def test_solid(self):
        for name, encoded in SOLID.items():
            z = self.root / name
            z.write_bytes(base64.b64decode(encoded))
            out = z.with_suffix("")
            self.assertIn("한글.txt", self.cli(name, "-n"))
            self.assertFalse(out.exists())
            self.cli(name)
            for item in ["한글.txt", "second"]:
                self.assertEqual((out / item).read_bytes(), b"sample" * 500)
            self.assertEqual((out / "empty").read_bytes(), b"")
            self.assertEqual(z.read_bytes(), base64.b64decode(encoded))
            self.assertIn("건너뜀 1건", self.cli(name))

    def test_tar_family(self):
        for name in ["plain.TAR", "group.TAR.GZ", "batch.tgz"]:
            mode = "w" if name == "plain.TAR" else "w:gz"
            with tarfile.open(self.root / name, mode) as a:
                root = tarfile.TarInfo("./")
                root.type = tarfile.DIRTYPE
                a.addfile(root)
                for path in ["./Top/Top/한글 日本語.txt", "./Top/Top/sub/中文"]:
                    t = tarfile.TarInfo(path)
                    t.size = 6
                    a.addfile(t, io.BytesIO(b"sample"))
        self.assertIn("미리보기 3건", self.cli("-n"))
        self.assertEqual(len(list(self.root.iterdir())), 3)
        self.assertIn("완료 3건", self.cli())
        for stem in ["plain", "group", "batch"]:
            for path in ["한글 日本語.txt", "sub/中文"]:
                self.assertEqual((self.root / stem / path).read_bytes(), b"sample")

    def test_gzip(self):
        z = self.root / "notes.txt.GZ"
        with z.open("wb") as f:
            with gzip.GzipFile(filename="ignored", mode="wb", fileobj=f) as stream:
                stream.write(b"one")
            f.write(gzip.compress(b"two"))
        out = self.root / "notes.txt"
        self.assertIn("notes.txt", self.cli("-n"))
        self.assertFalse(out.exists())
        self.cli()
        self.assertEqual(out.read_bytes(), b"onetwo")
        self.assertFalse((self.root / "ignored").exists())
        out.write_bytes(b"keep")
        self.cli()
        self.assertEqual(out.read_bytes(), b"keep")

    def test_tar_reject(self):
        for path, kind in [("../escape", tarfile.REGTYPE), ("/abs", tarfile.REGTYPE),
                           ("a", tarfile.SYMTYPE), ("b", tarfile.LNKTYPE),
                           ("c", tarfile.FIFOTYPE)]:
            with tarfile.open(self.root / "bad.tar", "w") as a:
                t = tarfile.TarInfo(path)
                t.type = kind
                t.linkname = "../escape"
                a.addfile(t)
            self.cli("bad.tar", code=1)
            self.assertFalse((self.root / "bad").exists())
            self.assertFalse((self.root.parent / "escape").exists())

    def test_damaged_archives(self):
        with tarfile.open(self.root / "bad.tgz", "w:gz") as a:
            a.addfile(tarfile.TarInfo("test"))
        (self.root / "bad.gz").write_bytes(gzip.compress(b"x"))
        for name, data in SOLID.items():
            (self.root / name).write_bytes(base64.b64decode(data))
        for z in list(self.root.iterdir()):
            z.write_bytes(z.read_bytes()[:len(z.read_bytes()) // 2])
            self.cli(z.name, code=1)
            self.assertFalse(z.with_suffix("").exists())
        write_zip(self.root / "valid.zip", ["ok"])
        self.assertIn("완료 1건", self.cli(code=1))
        self.assertTrue((self.root / "valid/ok").exists())

    def test_layout(self):
        for name, src, dst in [
            ("A", ["001.jpg", "002.jpg"], ["001.jpg", "002.jpg"]),
            ("B", ["B/", "B/b/001.jpg", "__MACOSX/._x", ".DS_Store"], ["001.jpg"]),
            ("C", ["XYZ/", "XYZ/abc.txt"], ["abc.txt"]),
            ("D", ["Photos/a", "Videos/b"], ["Photos/a", "Videos/b"]),
            ("E", ["X/Photos/y", "X/Thumbs.db"], ["Photos/y"]),
            ("F", ["폴더/한글 日本語 简体中文 繁體中文.txt"], ["한글 日本語 简体中文 繁體中文.txt"]),
            ("G", ["Top/Sub/Empty/", "Top/Sub/file"], ["Sub/Empty/", "Sub/file"]),
            ("H", ["H/foo", "other.txt"], ["H/foo", "other.txt"]),
        ]:
            with self.subTest(name=name):
                z = self.root / (name + ".ZIP")
                write_zip(z, src)
                original = z.read_bytes()
                log = self.cli(z.name, "--dry-run")
                self.assertIn(dst[0].rstrip("/"), log)
                self.assertFalse((self.root / name).exists())
                self.cli(z.name)
                for rel in dst:
                    out = self.root / name / rel
                    if rel.endswith("/"):
                        self.assertTrue(out.is_dir())
                    else:
                        self.assertEqual(out.read_bytes(), b"sample")
                self.assertEqual(z.read_bytes(), original)

    def test_encoding(self):
        for enc, text in [
            ("cp949", "한글 압축 파일 이름입니다"),
            ("cp932", "日本語のファイル名です"),
            ("gbk", "简体中文压缩文件测试"),
            ("big5", "繁體中文壓縮檔案測試"),
        ]:
            with self.subTest(encoding=enc):
                z = self.root / (enc + ".zip")
                legacy(z, text + ".txt", enc)
                self.assertIn(text, self.cli(z.name, "-n"))
                self.assertIn(text, self.cli(z.name, "-n", "--encoding", enc))
                self.cli(z.name, "-e", enc)
                self.assertTrue((self.root / enc / (text + ".txt")).is_file())

    def test_ambiguous(self):
        legacy(self.root / "guess.zip", "中文.txt", "gbk")
        self.assertIn("--encoding", self.cli(".", code=1))
        self.assertFalse((self.root / "guess").exists())
        self.cli("guess.zip", "-e", "gbk")
        self.assertTrue((self.root / "guess/中文.txt").is_file())

    def test_repeated_ambiguous_folder(self):
        # 같은 짧은 폴더명이 반복돼도 인코딩을 판단할 근거가 늘지는 않는다.
        z = self.root / "repeat.zip"
        write_zip(z, [f"qqqq/{i}.txt" for i in range(5)])
        z.write_bytes(z.read_bytes().replace(b"qqqq/", "中文/".encode("gbk")))
        self.assertIn("--encoding", self.cli(z.name, code=1))
        self.assertFalse((self.root / "repeat").exists())
        self.cli(z.name, "-e", "gbk")
        self.assertEqual(len(list((self.root / "repeat").glob("*.txt"))), 5)

    def test_batch(self):
        write_zip(self.root / "keep.zip", ["a"])
        (self.root / "keep").mkdir()
        (self.root / "keep/a").write_bytes(b"original")
        write_zip(self.root / "ok.zip", ["b"], zipfile.ZIP_STORED)
        (self.root / "bad.zip").write_bytes(b"broken")
        sub = self.root / "sub"
        sub.mkdir()
        write_zip(sub / "inner.zip", ["a"])
        self.cli(".", code=1)
        self.assertFalse((sub / "inner").exists())
        self.assertTrue((self.root / "ok/b").exists())
        self.cli(".", "-r", code=1)
        self.assertTrue((sub / "inner/a").exists())
        self.assertEqual((self.root / "keep/a").read_bytes(), b"original")

    def test_reject(self):
        for names in [["../x"], ["/x"], ["C:/x"], ["..\\escape"], ["x", "x/y"], ["A", "a"], ["é", "é"], ["__MACOSX/foo"]]:
            with self.subTest(names=names):
                write_zip(self.root / "reject.zip", names)
                self.cli("reject.zip", code=1)
                self.assertFalse((self.root / "reject").exists())
        with zipfile.ZipFile(self.root / "link.zip", "w") as z:
            link = zipfile.ZipInfo("link")
            link.create_system = 3
            link.external_attr = (stat.S_IFLNK | 0o777) << 16
            z.writestr(link, "../x")
        self.cli("link.zip", code=1)
        self.assertFalse((self.root / "link").exists())

    def test_crc(self):
        z = self.root / "crc.zip"
        write_zip(z, ["one", "two"], zipfile.ZIP_STORED)
        raw = z.read_bytes()
        pos = raw.rindex(b"sample")
        z.write_bytes(raw[:pos] + b"broken" + raw[pos+6:])
        self.cli(code=1)
        self.assertFalse((self.root / "crc").exists())

    def test_zero(self):
        with zipfile.ZipFile(self.root / "empty.zip", "w") as z:
            z.writestr("a", b"")
        self.cli()
        self.assertEqual((self.root / "empty/a").read_bytes(), b"")

if __name__ == "__main__":
    unittest.main(verbosity=2)
