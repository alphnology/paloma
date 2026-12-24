#!/usr/bin/env python3
"""Installer contracts run real shells with fixture downloads, never live APIs."""
import hashlib
import io
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile
import unittest

APP = 'paloma'
ROOT = Path(__file__).resolve().parents[1]


class InstallerTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix=f'{APP}-installer-')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.fixtures = self.root / 'fixtures'
        self.fixtures.mkdir()
        self.tools = self.root / 'tools'
        self.tools.mkdir()
        self.destination = self.root / 'install with spaces'
        self.binary = self.destination / APP
        self.env = dict(os.environ, PATH=f'{self.tools}{os.pathsep}{os.environ["PATH"]}',
                        FIXTURES=str(self.fixtures), REQUESTS=str(self.root / 'requests'),
                        FIXTURE_OS='Linux', FIXTURE_ARCH='x86_64', HOME=str(self.root),
                        FIXTURE_REPO=f'alphnology/{APP}')
        self.tool('uname', '#!/bin/sh\ncase "$1" in -s) echo "$FIXTURE_OS";; -m) echo "$FIXTURE_ARCH";; esac\n')
        # Stand in only for the transport; retain real hashing, extraction and installation.
        self.tool('curl', r"""#!/bin/sh
out=
while [ "$#" -gt 0 ]; do
    case "$1" in
        --output) out=$2; shift 2;;
        https://*) url=$1; shift;;
        *) shift;;
    esac
done
printf '%s\n' "$url" >> "$REQUESTS"
[ "${FAIL_DOWNLOAD:-}" != yes ] || exit 22
case "$url" in
    "https://github.com/$FIXTURE_REPO/releases/latest")
        printf 'https://github.com/%s/releases/tag/%s' "$FIXTURE_REPO" "${LATEST_TAG:-v1.2.3}";;
    "https://github.com/$FIXTURE_REPO/releases/download/v1.2.3/"*)
        cp "$FIXTURES/${url##*/}" "$out";;
    *) echo "Unexpected release URL: $url" >&2; exit 22;;
esac
""")
        self.payload = b'fixture binary; installers must never execute downloaded code\n'

    def tool(self, name, content):
        p = self.tools / name
        p.write_text(content)
        p.chmod(0o755)

    def archive(self, target='x86_64-unknown-linux-musl', member=APP, checksum='named'):
        name = f'{APP}-v1.2.3-{target}.tar.gz'
        path = self.fixtures / name
        with tarfile.open(path, 'w:gz') as tar:
            info = tarfile.TarInfo(member)
            info.size = len(self.payload)
            tar.addfile(info, io.BytesIO(self.payload))
            # A second file must never be installed or extracted to the destination.
            info = tarfile.TarInfo('README.md')
            info.size = 1
            tar.addfile(info, io.BytesIO(b'x'))
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        content = digest if checksum == 'plain' else f'{digest}  {name}'
        (self.fixtures / f'{name[:-7]}.sha256').write_text(content + '\n')
        return path

    def run_installer(self, *args, success=True):
        result = subprocess.run(['sh', str(ROOT / 'scripts' / 'install.sh'), '--install-dir',
                                 str(self.destination), *args], env=self.env,
                                capture_output=True, text=True)
        self.assertEqual(result.returncode == 0, success, result.stdout + result.stderr)
        if success:
            self.assertEqual(self.binary.read_bytes(), self.payload)
            self.assertTrue(os.access(self.binary, os.X_OK))
            self.assertEqual(sorted(p.name for p in self.destination.iterdir()), [APP])
        return result

    def existing(self):
        self.destination.mkdir()
        self.binary.write_bytes(b'previous installation')

    def test_latest_and_each_supported_platform(self):
        for system, arch, target in [
            ('Linux', 'x86_64', 'x86_64-unknown-linux-musl'),
            ('Linux', 'aarch64', 'aarch64-unknown-linux-musl'),
            ('Darwin', 'x86_64', 'x86_64-apple-darwin'),
            ('Darwin', 'arm64', 'aarch64-apple-darwin'),
        ]:
            with self.subTest(target=target):
                self.env.update(FIXTURE_OS=system, FIXTURE_ARCH=arch)
                self.archive(target)
                self.run_installer()
        requests = (self.root / 'requests').read_text()
        self.assertEqual(requests.count('/releases/latest'), 4)

    def test_pinned_version_and_architecture_skip_latest_lookup(self):
        self.archive('aarch64-unknown-linux-musl', checksum='plain')
        self.run_installer('--version', '1.2.3', '--arch', 'aarch64')
        self.assertNotIn('/releases/latest', (self.root / 'requests').read_text())

    def test_upgrade_replaces_existing_binary(self):
        self.existing()
        self.archive()
        self.run_installer('--version', 'v1.2.3')

    def test_corrupt_archive_preserves_existing_binary(self):
        self.existing()
        self.archive().write_bytes(b'corrupted download')
        result = self.run_installer('--version', '1.2.3', success=False)
        self.assertIn('checksum mismatch', result.stderr)
        self.assertEqual(self.binary.read_bytes(), b'previous installation')

    def test_checksum_rejects_malformed_wrong_filename_and_extra_lines(self):
        path = self.archive()
        checksum = path.with_name(path.name[:-7] + '.sha256')
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        for content in ('invalid', f'{digest}  wrong.tar.gz', f'{digest}\n{digest}\n'):
            with self.subTest(content=content):
                checksum.write_text(content)
                self.run_installer('--version', '1.2.3', success=False)
                self.assertFalse(self.destination.exists())

    def test_missing_archive_or_checksum_is_an_error(self):
        self.run_installer('--version', '1.2.3', success=False)
        path = self.archive()
        path.with_name(path.name[:-7] + '.sha256').unlink()
        self.run_installer('--version', '1.2.3', success=False)
        self.assertFalse(self.destination.exists())

    def test_download_error_preserves_existing_binary(self):
        self.existing()
        self.env['FAIL_DOWNLOAD'] = 'yes'
        self.run_installer(success=False)
        self.assertEqual(self.binary.read_bytes(), b'previous installation')

    def test_missing_executable_does_not_create_destination(self):
        self.archive(member='other')
        self.run_installer('--version', '1.2.3', success=False)
        self.assertFalse(self.destination.exists())

    def test_unsupported_platform_architecture_and_version_fail_before_download(self):
        for variable, value in [('FIXTURE_OS', 'FreeBSD'), ('FIXTURE_ARCH', 'i686')]:
            with self.subTest(variable=variable):
                old = self.env[variable]
                self.env[variable] = value
                self.run_installer('--version', '1.2.3', success=False)
                self.env[variable] = old
        for version in ('1.2.3-rc1', '../x', 'V1.2.3', '1.2.3\nmalformed'):
            self.run_installer('--version', version, success=False)
        self.assertFalse((self.root / 'requests').exists())

    def test_latest_must_resolve_to_a_stable_tag(self):
        self.env['LATEST_TAG'] = 'v1.2.3-rc1'
        self.run_installer(success=False)
        self.assertFalse(self.destination.exists())

    def test_missing_option_value_fails(self):
        self.run_installer('--version', success=False)

    def test_symlink_destination_is_not_overwritten(self):
        self.archive()
        self.destination.mkdir()
        target = self.root / 'keep'
        target.write_text('keep')
        self.binary.symlink_to(target)
        self.run_installer('--version', '1.2.3', success=False)
        self.assertEqual(target.read_text(), 'keep')


if __name__ == '__main__':
    unittest.main()
