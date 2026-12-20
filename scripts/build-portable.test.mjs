import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import test from 'node:test';

const script = fileURLToPath(new URL('./build-portable.ps1', import.meta.url));
const sourceCommit = spawnSync('git', ['rev-parse', 'HEAD'], { encoding: 'utf8' }).stdout.trim();
const hash = (bytes) => createHash('sha256').update(bytes).digest('hex');

for (const scenario of ['success', 'archive failure', 'missing notice', 'missing MPL source', 'notice traversal', 'changed notice', 'unknown DLL', 'wrong source commit']) {
  test(`portable packaging: ${scenario}`, { skip: process.platform !== 'win32' }, (t) => {
    const tempRoot = resolve(tmpdir());
    const fixture = mkdtempSync(join(tempRoot, 'sotto-packaging-test-'));
    t.after(() => {
      assert.equal(dirname(fixture), tempRoot);
      rmSync(fixture, { recursive: true, force: true });
    });
    const binary = join(fixture, 'binary');
    const scratch = join(fixture, 'scratch');
    mkdirSync(binary);
    mkdirSync(scratch);
    mkdirSync(join(binary, 'bin'));
    const notices = join(fixture, 'notices');
    mkdirSync(join(notices, 'native'), { recursive: true });
    mkdirSync(join(notices, 'sources'), { recursive: true });
    if (scenario !== 'missing MPL source') mkdirSync(join(notices, 'sources', 'synthetic-mpl'), { recursive: true });
    mkdirSync(join(notices, 'rust'), { recursive: true });
    mkdirSync(join(notices, 'npm'), { recursive: true });
    const files = [];
    for (const name of ['SOURCE-ACCESS.md', 'native/Microsoft-WebView2-1.0.3800.47-LICENSE.txt', 'native/Microsoft-WebView2-1.0.3800.47-NOTICE.txt', 'sources/eigen-5.0.1.tar.gz', 'sources/synthetic-mpl/lib.rs', 'rust/LICENSE', 'npm/LICENSE']) {
      if (scenario === 'missing notice' && name === 'rust/LICENSE') continue;
      if (scenario === 'missing MPL source' && name === 'sources/synthetic-mpl/lib.rs') continue;
      writeFileSync(join(notices, name), `synthetic ${name}`);
      files.push({ path: name, sha256: hash(readFileSync(join(notices, name))) });
    }
    writeFileSync(join(notices, 'native-components.json'), JSON.stringify({
      sourceCommit, eigen: { correspondingSource: 'sources/eigen-5.0.1.tar.gz', sha256: hash(readFileSync(join(notices, 'sources/eigen-5.0.1.tar.gz'))) },
    }));
    writeFileSync(join(notices, 'model-license-inventory.json'), JSON.stringify({ artifacts: [{ model: 'synthetic' }], sources: { synthetic: {} } }));
    for (const name of ['native-components.json', 'model-license-inventory.json']) files.push({ path: name, sha256: hash(readFileSync(join(notices, name))) });
    if (scenario === 'notice traversal') files.push({ path: '../README.txt', sha256: '0'.repeat(64) });
    writeFileSync(join(notices, 'NOTICE-INDEX.json'), JSON.stringify({
      commit: scenario === 'wrong source commit' ? '0'.repeat(40) : sourceCommit, files,
      rustPackages: [{ name: 'synthetic-mpl', license: 'MPL-2.0', notices: ['rust/LICENSE'], correspondingSource: 'sources/synthetic-mpl' }],
      npmPackages: [{ name: 'synthetic-npm', license: 'MIT', notices: ['npm/LICENSE'] }],
    }));
    if (scenario === 'changed notice') writeFileSync(join(notices, 'rust/LICENSE'), 'changed');
    writeFileSync(join(binary, 'bin/sotto.exe'), 'synthetic CLI');
    for (const name of ['Sotto.exe', 'onnxruntime.dll', 'onnxruntime_providers_shared.dll', 'sherpa-onnx-c-api.dll', 'sherpa-onnx-cxx-api.dll', 'sotto-gigaam-runtime.dll', 'GIGAAM-RUNTIME-LICENSE.txt']) {
      writeFileSync(join(binary, name), `synthetic ${name}`);
    }
    if (scenario === 'unknown DLL') writeFileSync(join(binary, 'unreviewed.dll'), 'synthetic DLL');
    const output = scenario === 'archive failure' ? join(fixture, 'not-a-directory', 'portable.zip') : join(fixture, 'portable.zip');
    if (scenario === 'archive failure') writeFileSync(join(fixture, 'not-a-directory'), 'blocks archive directory');
    const result = spawnSync('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', script, '-BinaryDirectory', binary, '-OutputPath', output, '-NoticeDirectory', notices], {
      encoding: 'utf8', env: { ...process.env, PSModulePath: '', TEMP: scratch, TMP: scratch },
    });
    if (scenario !== 'success') {
      assert.notEqual(result.status, 0);
      const expected = { 'missing notice': 'Missing dependency notice', 'missing MPL source': 'Missing MPL source', 'notice traversal': 'Invalid notice path', 'changed notice': 'Dependency file missing, duplicated or changed', 'unknown DLL': 'Unreviewed portable DLLs', 'wrong source commit': 'Incorrect source commit' }[scenario];
      if (expected) assert.ok(`${result.stdout}\n${result.stderr}`.includes(expected), result.stderr);
    }
    else assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(readdirSync(scratch), [], 'temporary package contents must not remain');
    if (scenario === 'success') {
      const archive = spawnSync('tar.exe', ['-tf', output], { encoding: 'utf8' });
      assert.equal(archive.status, 0, archive.stderr);
      const members = archive.stdout.split(/\r?\n/);
      assert.ok(members.includes('sotto-gigaam-runtime.dll'));
      assert.ok(members.includes('GIGAAM-RUNTIME-LICENSE.txt'));
      assert.ok(members.includes('Sotto.exe'));
      assert.ok(members.includes('bin/sotto.exe'));
      assert.ok(members.includes('portable.flag'));
      for (const name of ['LICENSE', 'LICENSE.MD', 'LICENSE.MD.sha256', 'LICENSE_SCOPE.md', 'VOICE-GLOW-LICENSE.txt', 'RUSSIAN-DICTIONARY-LICENSE.txt', 'licenses/NOTICE-INDEX.json', 'licenses/SOURCE-ACCESS.md', 'licenses/model-license-inventory.json', 'licenses/native/Microsoft-WebView2-1.0.3800.47-LICENSE.txt', 'licenses/sources/synthetic-mpl/lib.rs']) {
        assert.ok(members.includes(name), `missing ${name}`);
      }
      assert.ok(!members.includes('sottoctl.exe'));
    }
  });
}
