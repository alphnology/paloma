#!/usr/bin/env python3
"""Verify architecture selection and failure handling without requiring a Mac runner."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


class RosettaPreflightTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='paloma-rosetta-')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.tools = self.root / 'tools'
        self.tools.mkdir()
        self.trace = self.root / 'trace.jsonl'
        self.env = dict(os.environ, PATH=f'{self.tools}{os.pathsep}{os.environ["PATH"]}',
                        ROSETTA_TRACE=str(self.trace), FIXTURE_OS='Darwin',
                        FIXTURE_ARCH='arm64', CARGO_TARGET_DIR=str(self.root / 'target with spaces'),
                        CARGO_BUILD_TARGET='aarch64-apple-darwin',
                        CARGO_TARGET_X86_64_APPLE_DARWIN_RUNNER='false',
                        CARGO_PROFILE_DEV_DEBUG='', CARGO_PROFILE_TEST_DEBUG='')
        for key in ('PALOMAR_CHECK_UI', 'PALOMAR_CHECK_DEPS'):
            self.env.pop(key, None)
        self.tool('uname', '''#!/bin/sh
case "$1" in -s) echo "$FIXTURE_OS";; -m) echo "$FIXTURE_ARCH";; esac
''')
        self.tool('rustup', '''#!/bin/sh
[ "$*" = 'target list --installed' ] || exit 1
printf '%s\n' aarch64-apple-darwin
if [ -z "${MISSING_TARGET:-}" ]; then printf '%s\n' x86_64-apple-darwin; fi
''')
        self.tool('cargo', '''#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
args=sys.argv[1:]
with open(os.environ['ROSETTA_TRACE'], 'a') as f:
    f.write(json.dumps({'tool':'cargo', 'args':args, 'target':os.environ.get('CARGO_BUILD_TARGET'),
                        'runner':os.environ.get('CARGO_TARGET_X86_64_APPLE_DARWIN_RUNNER'),
                        'debug':os.environ.get('CARGO_PROFILE_DEV_DEBUG')})+'\\n')
if os.environ.get('FAIL_CARGO') == args[0]: sys.exit(1)
if args[0] == 'build':
    p=Path(os.environ['CARGO_TARGET_DIR'])/os.environ['CARGO_BUILD_TARGET']/'dist/paloma'
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text('#!/bin/sh\\necho fixture-version\\n')
    p.chmod(0o755)
''')
        self.tool('arch', '''#!/usr/bin/env python3
import json, os, subprocess, sys
args=sys.argv[1:]
with open(os.environ['ROSETTA_TRACE'], 'a') as f:
    f.write(json.dumps({'tool':'arch', 'args':args})+'\\n')
if os.environ.get('MISSING_ROSETTA'): sys.exit(1)
assert args[0] == '-x86_64'
sys.exit(subprocess.run(args[1:]).returncode)
''')
        self.tool('lipo', '''#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
args=sys.argv[1:]
with open(os.environ['ROSETTA_TRACE'], 'a') as f:
    f.write(json.dumps({'tool':'lipo', 'args':args})+'\\n')
# Apple's lipo treats every token after -verify_arch as an architecture.
assert Path(args[0]).is_file()
assert args[1:] == ['-verify_arch','x86_64']
sys.exit(1 if os.environ.get('WRONG_BINARY_ARCH') else 0)
''')

    def tool(self, name, content):
        p = self.tools / name
        p.write_text(content)
        p.chmod(0o755)

    def run_script(self, success=True):
        result = subprocess.run(['sh', str(ROOT / 'scripts/preflight-macos-rosetta.sh')],
                                env=self.env, text=True, capture_output=True)
        self.assertEqual(result.returncode == 0, success, result.stdout + result.stderr)
        return result

    def events(self):
        return [json.loads(line) for line in self.trace.read_text().splitlines()] if self.trace.exists() else []

    def test_full_validation_targets_intel_and_executes_release_through_rosetta(self):
        result = self.run_script()
        events = self.events()
        cargo = [e for e in events if e['tool'] == 'cargo']
        self.assertTrue(cargo)
        for e in cargo:
            self.assertEqual(e['target'], 'x86_64-apple-darwin')
            self.assertEqual(e['runner'], 'arch -x86_64')
            self.assertEqual(e['debug'], '0')
        self.assertIn(['test', '--workspace', '--locked'], [e['args'] for e in cargo])
        self.assertIn(['build', '--package', 'paloma-cli', '--bin', 'paloma', '--profile', 'dist', '--locked'], [e['args'] for e in cargo])
        self.assertEqual(cargo[0]['args'], ['test', '--workspace', '--locked'])
        smoke = [e for e in events if e['tool'] == 'arch' and e['args'][-1] == '--version']
        self.assertEqual(len(smoke), 1)
        self.assertEqual(smoke[0]['args'][1], str(self.root / 'target with spaces/x86_64-apple-darwin/dist/paloma'))
        self.assertIn('fixture-version', result.stdout)

    def test_rejects_non_macos_host_before_invoking_build_tools(self):
        self.env['FIXTURE_OS'] = 'Linux'
        self.run_script(success=False)
        self.assertEqual(self.events(), [])

    def test_rejects_intel_host_before_invoking_build_tools(self):
        self.env['FIXTURE_ARCH'] = 'x86_64'
        self.run_script(success=False)
        self.assertEqual(self.events(), [])

    def test_missing_rosetta_fails_before_compilation(self):
        self.env['MISSING_ROSETTA'] = '1'
        self.run_script(success=False)
        self.assertFalse(any(e['tool'] == 'cargo' for e in self.events()))

    def test_missing_target_for_active_toolchain_fails_before_compilation(self):
        self.env['MISSING_TARGET'] = '1'
        result = self.run_script(success=False)
        self.assertIn('active Rust toolchain', result.stderr)
        self.assertIn('rustup target add x86_64-apple-darwin', result.stderr)
        self.assertFalse(any(e['tool'] == 'cargo' for e in self.events()))

    def test_workspace_test_failure_stops_distribution_build(self):
        self.env['FAIL_CARGO'] = 'test'
        self.run_script(success=False)
        commands = [e['args'] for e in self.events() if e['tool'] == 'cargo']
        self.assertFalse(any(args[0] == 'build' for args in commands))

    def test_wrong_binary_architecture_stops_version_smoke(self):
        self.env['WRONG_BINARY_ARCH'] = '1'
        self.run_script(success=False)
        self.assertFalse(any(e['tool'] == 'arch' and e['args'][-1] == '--version' for e in self.events()))


if __name__ == '__main__':
    unittest.main()
