// SPDX-License-Identifier: LicenseRef-ITex-1.0.0
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const bytes = readFileSync(new URL('../LICENSE.MD', import.meta.url));
const text = new TextDecoder('utf-8', { fatal: true }).decode(bytes);
const checksum = readFileSync(new URL('../LICENSE.MD.sha256', import.meta.url), 'utf8').trim();
const clauses = (version) => [...version.matchAll(/^\*\*(\d+\.\d+)\./gm)].map((match) => match[1]);

test('ITex edition matches the published digest and both versions have matching clause numbers', () => {
  assert.equal(checksum, `${createHash('sha256').update(bytes).digest('hex')}  LICENSE.MD`);
  assert.match(text, /^# ITex License 1\.0\.0\r?\n/);
  const versions = text.split(/^## Русский\r?$/m);
  assert.equal(versions.length, 2);
  const [en, ru] = versions;
  const sectionNumbers = (version) => [...version.matchAll(/^### (\d+)\./gm)].map((match) => match[1]);
  assert.deepEqual(sectionNumbers(en), Array.from({ length: 11 }, (_, i) => String(i + 1)));
  assert.deepEqual(sectionNumbers(en), sectionNumbers(ru));
  assert.equal(clauses(en).length, 44);
  assert.deepEqual(clauses(en), clauses(ru));
  for (const [english, russian] of [
    [/ten \(10\)/gi, /деся(?:ть|ти) \(10\)/gi],
    [/twelve \(12\)/gi, /двенадцати \(12\)/gi],
    [/thirty \(30\)/gi, /тридцати \(30\)/gi],
  ]) assert.equal([...en.matchAll(english)].length, [...ru.matchAll(russian)].length);
  assert.match(en, /original MIT license of Sotto/);
  assert.match(ru, /исходная лицензия MIT проекта Sotto/iu);
  assert.match(en, /Except for eligibility confirmation under Section 8\.1/);
  assert.match(ru, /Кроме подтверждения соответствия по пункту 8\.1/);
});
