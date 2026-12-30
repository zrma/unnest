"""표준 라이브러리만 사용해 실제 CLI와 여러 문자셋의 ZIP을 검사한다."""
import stat
import subprocess
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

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


class Cli(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.root = Path(d.name) / "테스트 中文 日本語"
        self.root.mkdir()

    def cli(self, *args, code=0):
        p = subprocess.run([EXE, *args], cwd=self.root, capture_output=True, timeout=10)
        log = (p.stdout + p.stderr).decode()
        self.assertEqual(p.returncode, code, log)
        self.assertFalse(list(self.root.glob(".unnest-tmp-*")))
        return log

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
