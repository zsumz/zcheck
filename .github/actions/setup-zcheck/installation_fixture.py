"""Run isolated installer scenarios and return observations to Rust specifications."""

from __future__ import annotations

from contextlib import redirect_stdout
import hashlib
import io
import json
from pathlib import Path
import sys
import tarfile
import tempfile
from unittest import mock
import zipfile

import install


def selected_release(version: str, runner_os: str, runner_arch: str) -> dict:
    selected = install.release(version, runner_os, runner_arch)
    return {
        "target": selected.target,
        "extension": selected.extension,
        "binary": selected.binary,
        "url": selected.url,
        "archive": selected.archive,
    }


def error_from(operation):
    try:
        operation()
    except ValueError as error:
        return str(error)
    return None


def release_error(version: str, runner_os: str, runner_arch: str):
    return error_from(lambda: install.release(version, runner_os, runner_arch))


def digest_error(digest: str):
    return error_from(lambda: install.expected_digest(digest))


def extract_binary(runner_os: str) -> dict:
    with tempfile.TemporaryDirectory(prefix="setup-zcheck-test-") as temporary:
        root = Path(temporary)
        selected = install.release("0.0.1", runner_os, "X64")
        archive = root / selected.archive
        payload = f"binary-{runner_os}".encode()
        write_archive(archive, selected, payload)
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        output = install.install_archive(archive, selected, digest, root / "out")
        return {
            "extension": selected.extension,
            "binary": selected.binary,
            "payload": output.read_bytes().decode("ascii"),
        }


def invalid_archives() -> dict:
    with tempfile.TemporaryDirectory(prefix="setup-zcheck-test-") as temporary:
        root = Path(temporary)
        selected = install.release("0.0.1", "Linux", "X64")
        archive = root / selected.archive
        write_archive(archive, selected, b"binary")
        mismatch = error_from(
            lambda: install.install_archive(archive, selected, "0" * 64, root / "mismatch")
        )
        with tarfile.open(archive, "w:gz") as package:
            add_tar_file(package, selected.binary, b"one")
            add_tar_file(package, selected.binary, b"two")
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        duplicate = error_from(
            lambda: install.install_archive(archive, selected, digest, root / "duplicate")
        )
        return {"mismatch": mismatch, "duplicate": duplicate}


def expanded_binary_error():
    with tempfile.TemporaryDirectory(prefix="setup-zcheck-test-") as temporary:
        root = Path(temporary)
        selected = install.release("0.0.1", "Linux", "X64")
        archive = root / selected.archive
        write_archive(archive, selected, b"too-large")
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        with mock.patch.object(install, "MAX_ARCHIVE_BYTES", 8):
            return error_from(
                lambda: install.install_archive(archive, selected, digest, root / "bounded")
            )


def calls(recorded: mock.Mock) -> list[dict]:
    return [{"args": call.args, "kwargs": call.kwargs} for call in recorded.call_args_list]


def verify_identity() -> dict:
    binary = Path("zcheck")
    passing = mock.Mock(returncode=0, stdout="zcheck 0.0.1\n")
    with mock.patch.object(install.subprocess, "run", return_value=passing) as run:
        install.verify(binary, "0.0.1")
        observed_calls = calls(run)
    failing = mock.Mock(returncode=0, stdout="zcheck 0.0.2\n")
    with mock.patch.object(install.subprocess, "run", return_value=failing):
        mismatch = error_from(lambda: install.verify(binary, "0.0.1"))
    return {"calls": observed_calls, "mismatch": mismatch}


def main_installation() -> dict:
    with tempfile.TemporaryDirectory(prefix="setup-zcheck-test-") as temporary:
        root = Path(temporary)
        selected = install.release("0.0.1", "Linux", "X64")
        source = root / "source.tar.gz"
        write_archive(source, selected, b"binary")
        github_path = root / "github-path"
        github_path.touch()
        environment = {
            "ZCHECK_SETUP_VERSION": selected.version,
            "ZCHECK_SETUP_SHA256": hashlib.sha256(source.read_bytes()).hexdigest(),
            "RUNNER_OS": "Linux",
            "RUNNER_ARCH": "X64",
            "RUNNER_TEMP": str(root),
            "GITHUB_PATH": str(github_path),
        }
        downloaded_urls = []

        def local_download(url: str, destination: Path) -> None:
            downloaded_urls.append(url)
            destination.write_bytes(source.read_bytes())

        with (
            mock.patch.dict(install.os.environ, environment, clear=True),
            mock.patch.object(install, "download", side_effect=local_download),
            mock.patch.object(install, "verify") as verify,
            redirect_stdout(io.StringIO()),
        ):
            status = install.main()
        binary = root / f"zcheck-{selected.version}" / "bin" / "zcheck"
        return {
            "status": status,
            "downloaded_urls": downloaded_urls,
            "release_url": selected.url,
            "verify_calls": calls(verify),
            "binary": str(binary),
            "directory": str(binary.parent),
            "github_path": github_path.read_text(encoding="utf-8"),
        }


def write_archive(path: Path, selected: install.Release, payload: bytes) -> None:
    if selected.extension == "zip":
        with zipfile.ZipFile(path, "w") as package:
            package.writestr(selected.binary, payload)
    else:
        with tarfile.open(path, "w:gz") as package:
            add_tar_file(package, selected.binary, payload)


def add_tar_file(package: tarfile.TarFile, name: str, payload: bytes) -> None:
    entry = tarfile.TarInfo(name)
    entry.size = len(payload)
    entry.mode = 0o755
    package.addfile(entry, io.BytesIO(payload))


def encode_path(value):
    if isinstance(value, Path):
        return {"path": str(value)}
    raise TypeError(f"cannot encode fixture value {value!r}")


SCENARIOS = {
    "release": selected_release,
    "release_error": release_error,
    "digest_error": digest_error,
    "extract_binary": extract_binary,
    "invalid_archives": invalid_archives,
    "expanded_binary_error": expanded_binary_error,
    "verify_identity": verify_identity,
    "main_installation": main_installation,
}


if __name__ == "__main__":
    print(json.dumps(SCENARIOS[sys.argv[1]](*sys.argv[2:]), default=encode_path))
