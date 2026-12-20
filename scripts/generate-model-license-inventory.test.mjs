// SPDX-License-Identifier: LicenseRef-ITex-1.0.0
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { modelLicenseInventory } from './generate-model-license-inventory.mjs';

const catalog = readFileSync(new URL('../desktop/src-tauri/src/model.rs', import.meta.url), 'utf8');
const sources = JSON.parse(readFileSync(new URL('../docs/licenses/model-license-sources.json', import.meta.url), 'utf8'));

test('all catalog artifacts have pinned, reviewed source provenance', () => {
  const index = modelLicenseInventory(catalog, sources);
  const whisper = index.artifacts.filter((artifact) => artifact.repository === 'ggerganov/whisper.cpp');
  assert.equal(whisper.length, 10);
  assert.ok(whisper.every((artifact) => artifact.revision === '5359861c739e955e79d9a303bcbc70fb988958b1'));
  assert.equal(whisper.find((artifact) => artifact.model === 'turbo').quantizationLabel, 'q8_0');
  assert.equal(whisper.find((artifact) => artifact.model === 'tiny').quantizationLabel, null);
  assert.ok(index.artifacts.every(({ model, sha256, bytes, repository, revision }) => model && /^[a-f0-9]{64}$/.test(sha256) && bytes > 0 && /^[a-f0-9]{40}$/.test(revision) && index.sources[repository].evidence.length));
  assert.match(index.sources['csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-2024-07-17'].status_en, /not cleared/);
});

test('an unpinned URL or unknown licensing source requires review', () => {
  assert.throws(() => modelLicenseInventory(catalog.replace(/\/resolve\/[a-f0-9]{40}\//, '/resolve/main/'), sources), /exact reviewed revision/);
  const missing = { ...sources };
  delete missing['ai-babai/gigaam-v4-onnx'];
  assert.throws(() => modelLicenseInventory(catalog, missing), /Review model license provenance/);
});
