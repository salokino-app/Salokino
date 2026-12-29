#!/usr/bin/env python3
"""Offline test of the demo setup scripts against a local HTTP server.

Usage: python3 scripts/demo-library/test-setup.py [bash|powershell|pwsh]
Needs ffmpeg and curl.
"""

import hashlib
import http.server
import json
import pathlib
import subprocess
import sys
import tempfile
import threading
import zipfile

SCRIPTS = pathlib.Path(__file__).resolve().parent.parent
SHELL = sys.argv[1] if len(sys.argv) > 1 else "bash"


class Handler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.path == "/partial":
            # Announces more than it sends, like a connection lost mid-download.
            self.send_response(200)
            self.send_header("Content-Length", "100")
            self.end_headers()
            self.wfile.write(b"x" * 40)
            self.close_connection = True
            return
        super().do_GET()


def ffmpeg(*args):
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", *args], check=True)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = pathlib.Path(tmp)
        web, repo, target = root / "web", root / "repo", root / "my library"
        web.mkdir()
        (repo / "lyrics").mkdir(parents=True)
        (repo / "lyrics" / "song.lrc").write_text("[00:01.00]la\n", encoding="utf-8")

        picture = ["-f", "lavfi", "-i", "testsrc2=size=64x64:rate=5:duration=1"]
        tone = ["-f", "lavfi", "-i", "sine=duration=1"]
        ffmpeg(*picture, *tone, "-shortest", str(web / "deadline.mp4"))
        ffmpeg(*tone, str(web / "deadline_desc.mp4"))
        for language in ("en", "es", "it"):
            (web / f"deadline_captions_{language}.vtt").write_text(
                "WEBVTT\n\n00:00.000 --> 00:01.000\nHi\n", encoding="utf-8"
            )
        for name in ("film.mp4", "song.ogg", "show.mp3", "member.bin"):
            (web / name).write_bytes(name.encode() * 100)
        with zipfile.ZipFile(web / "episode.zip", "w") as archive:
            archive.write(web / "member.bin", "member.bin")

        server = http.server.ThreadingHTTPServer(
            ("127.0.0.1", 0), lambda *a: Handler(*a, directory=str(web))
        )
        threading.Thread(target=server.serve_forever, daemon=True).start()
        base = f"http://127.0.0.1:{server.server_port}/"

        def remote(name, source=None, **extra):
            data = (web / (source or name)).read_bytes()
            record = {"url": base + name, "bytes": len(data)}
            record["sha256"] = hashlib.sha256(data).hexdigest()
            return record | extra

        def item(kind, path, files, **extra):
            licence = {"id": "CC0", "url": "u", "evidenceUrl": "e"}
            fields = {"id": path, "kind": kind, "title": path, "installPath": path}
            fields |= {"creator": "c", "sourceUrl": "s", "attribution": "a"}
            return fields | {"licence": licence, "files": files} | extra

        roles = [
            ("deadline.mp4", "original-picture-and-audio"),
            ("deadline_desc.mp4", "described-audio"),
            ("deadline_captions_en.vtt", "english-subtitles"),
            ("deadline_captions_es.vtt", "spanish-subtitles"),
            ("deadline_captions_it.vtt", "italian-subtitles"),
        ]
        member = remote(
            "episode.zip",
            archiveMember="member.bin",
        )
        # The primary URL is missing, so the alternate archive is used.
        mirrored = remote("gone.webm", "member.bin")
        mirrored["alternate"] = remote("episode.zip", archiveMember="member.bin")
        items = [
            item("film", "films/Wing It! (2023).mp4", [remote("film.mp4")]),
            item("film", "films/mirror.webm", [mirrored]),
            item(
                "film",
                "films/video-final-v2.mkv",
                [remote(name, role=role) for name, role in roles],
                setup={"recipe": "deadline-mkv", "subtitlePath": "films/video-final-v2.srt"},
            ),
            item("series-episode", "series/It's/S01E01.mp4", [member]),
            item(
                "music-track",
                "music/song.ogg",
                [remote("song.ogg"), {"repoPath": "lyrics/song.lrc", "installPath": "music/song.lrc"}],
            ),
            item("podcast-episode", "podcasts/Show/1.mp3", [remote("show.mp3")]),
        ]
        manifest = repo / "manifest.json"

        def run(*options, entries=items):
            manifest.write_text(json.dumps({"items": entries}), encoding="utf-8")
            if SHELL == "bash":
                flags = {"manifest": "--manifest", "verify": "--verify", "no-tests": "--no-tests"}
                command = ["bash", str(SCRIPTS / "demo-setup.sh")]
            else:
                flags = {"manifest": "-Manifest", "verify": "-Verify", "no-tests": "-NoTests"}
                command = [SHELL, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]
                command.append(str(SCRIPTS / "demo-setup.ps1"))
            command += [flags["manifest"], str(manifest), flags["no-tests"]]
            command += [flags[option] for option in options]
            done = subprocess.run(
                [*command, str(target)], capture_output=True, text=True, check=False
            )
            return done.returncode, done.stdout + done.stderr

        def check(label, result, code, *expected):
            status, output = result
            missing = [text for text in expected if text not in output]
            if status != code or missing:
                sys.exit(f"FAIL {label}: exit {status}, missing {missing}\n{output}")
            print(f"ok: {label}")

        check("first install", run(), 0, "Installed: 6", "film: 3/3", "music-track: 1/1")
        installed = [i["installPath"] for i in items] + ["films/video-final-v2.srt", "music/song.lrc"]
        assert all((target / path).is_file() for path in installed)
        assert (target / "ATTRIBUTION.md").is_file()
        check("repeat", run(), 0, "Installed: 0, already there: 6")
        check("verify", run("verify"), 0, "podcast-episode: 1/1")

        (target / "notes.txt").write_text("mine")
        (target / "films" / "mirror.webm").write_text("my own file")
        check("keeps a user file", run(), 1, "not written by this script", "film: 2/3")
        assert (target / "films" / "mirror.webm").read_text() == "my own file"
        assert (target / "notes.txt").read_text() == "mine"
        check("verify reports it", run("verify"), 1, "changed or incomplete: films/mirror.webm")
        (target / "films" / "mirror.webm").unlink()
        check("repairs a missing file", run(), 0, "Installed: 1, already there: 5")

        broken = [
            item("film", "films/partial.mp4", [remote("partial", "film.mp4") | {"bytes": 100}]),
            item("film", "films/hash.mp4", [remote("film.mp4") | {"sha256": "0" * 64}]),
            item("film", "films/absent.mp4", [remote("absent.mp4", "film.mp4")]),
        ]
        check(
            "reports failed downloads",
            run(entries=items + broken),
            1,
            "partial download, got 40 of 100 bytes",
            "wrong SHA-256",
            "download failed",
            "film: 3/6",
        )
        assert not any((target / "films" / f"{n}.mp4").exists() for n in ("partial", "hash", "absent"))
        assert not list(target.glob(".salokino-demo-tmp*"))
        server.shutdown()


main()
