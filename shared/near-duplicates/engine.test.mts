import { withJavascriptOracle } from '../engine/notices/javascript-oracle.mts';
import { withEngineNotices } from '../engine/notices/notice-scope.mts';
import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { findNearDuplicates } from './engine.mts';
import type { NearFinding } from './engine.mts';
import { normalizeTree } from './tree/shape.mts';
import { COPIES as FIXTURE } from './test-support/copies.mts';
import { javascriptUnits } from './test-support/javascript.mts';

function summary(findings: readonly NearFinding[]) {
  return findings.map(({ verdict, units, templateHash }) => ({ verdict, units, templateHash }));
}

const LONE = '\uD83D';
const LAST_CHARACTER = '\u{10FFFF}';
const MARKED = [
  `function markLeft(text) {\n  const mark = '${LONE}';\n  let result = '';\n  for (const part of text.split(',')) {`,
  `    if (part.length > 0) {\n      result = result + mark + part.trim() + '${LONE}x';\n    }\n  }`,
  '  return result;\n}',
].join('\n');

function functionsOf(source: string): string[] {
  return source.split(/\n(?=function )/u);
}

const ENGINE_SCRIPT = [
  "const fs = require('node:fs');",
  "const rows = fs.readFileSync(process.argv[4], 'utf8').split('\\n').filter(Boolean);",
  'const [header, ...trees] = rows.map((row) => JSON.parse(row));',
  'const lines = trees.map((tree) => ({ size: 40, tree }));',
  'for (const list of header.lists) {',
  '  const members = list.map((item) => item[0]);',
  '  const pairs = members.flatMap((one, at) => members.slice(at + 1).map((other, step) => [at, at + 1 + step]));',
  '  lines.push({ members, pairs });',
  '}',
  "fs.writeFileSync(process.argv[6], lines.map((line) => JSON.stringify(line)).join('\\n') + '\\n');",
].join('\n');

describe('finding near-duplicate functions', () => {
  it('reads a break that carries a value, as Rust trees do', () => {
    const value = { kind: 'literal', children: [] };

    expect(normalizeTree({ kind: 'break', children: [value] }).children).toHaveLength(1);
    expect(() => normalizeTree({ kind: 'break', children: [value, value] })).toThrow('break');
  });

  it('gives the same verdicts and template hashes on every machine', () => {
    const findings = findNearDuplicates(javascriptUnits(FIXTURE, { file: 'copies.js' }));

    expect(summary(findings)).toEqual([
      {
        verdict: 'same',
        units: ['copies.js#addWeights', 'copies.js#sumWeights'],
        templateHash: '4b6b5a109d30c328651d32ec017b08ef4483169dc367d7a6d46138e5bc61f95b',
      },
      {
        verdict: 'parameterizable',
        units: ['copies.js#alignBottom', 'copies.js#alignTop'],
        templateHash: 'ba686ce8b3a03d95c05d60452648d3fe51092f7ffce121c325ff2286ef4765b2',
      },
      {
        verdict: 'partial-run',
        units: ['copies.js#jwkMiddleware', 'copies.js#jwtMiddleware'],
        templateHash: '4703b158e9b4619b3b3c8eb7f96e621d4b4972d24c68267ccb7820a1ba195a6b',
      },
      {
        verdict: 'parameterizable',
        units: ['copies.js#readUri', 'copies.js#readUrl'],
        templateHash: 'f225212a7deca7752de2be023b10cd754905e9e2b3eddf80da77c95f760ce635',
      },
    ]);
  });

  it('keeps identities when functions move within or across files', () => {
    const before = findNearDuplicates(javascriptUnits(FIXTURE, { file: 'copies.js' }));
    const moved = functionsOf(FIXTURE).reverse().join('\n\n\n');
    const units = javascriptUnits(moved, { file: 'copies.js' }).map((unit, index) => ({
      ...unit,
      file: index % 2 === 0 ? 'copies.js' : 'other/copies.js',
    }));
    const after = findNearDuplicates(units);

    expect(after.map(({ identity }) => identity)).toEqual(before.map(({ identity }) => identity));
  });

  it('keeps the template hash when locals are renamed or a copy is renamed', () => {
    const base = findNearDuplicates(javascriptUnits(FIXTURE, { file: 'copies.js' }));
    const renamed = FIXTURE.replaceAll('selected', 'chosen')
      .replaceAll('alignTop', 'zAlignTop')
      .replaceAll('sumWeights', 'aSumWeights');
    const after = findNearDuplicates(javascriptUnits(renamed, { file: 'copies.js' }));

    expect(after.map(({ templateHash }) => templateHash).sort()).toEqual(
      base.map(({ templateHash }) => templateHash).sort(),
    );
  });

  it('gives the same findings whatever order the functions arrive in', () => {
    const units = javascriptUnits(FIXTURE, { file: 'copies.js' });

    expect(findNearDuplicates([...units].reverse())).toEqual(findNearDuplicates(units));
  });

  it('compares only pairs that involve a changed function in a change-scoped run', () => {
    const units = javascriptUnits(FIXTURE, { file: 'copies.js' });
    const findings = findNearDuplicates(units, { changed: ['copies.js#readUri'] });

    expect(summary(findings).map(({ units: pair }) => pair)).toEqual([
      ['copies.js#readUri', 'copies.js#readUrl'],
    ]);
  });

  it('describes the parameters a fix would need, with the source lines of both sides', () => {
    const [finding] = findNearDuplicates(javascriptUnits(FIXTURE, { file: 'copies.js' }), {
      changed: ['copies.js#readUri'],
    });

    expect(
      finding?.parameters.map(({ kind, a, b }) => [kind, a.value, b.value, a.start, b.start]),
    ).toEqual([['type', 'URI', 'URL', 19, 7]]);
    expect(finding?.rewritten).toBe(true);
  });

  it.each([
    ['a lone surrogate', LONE],
    ['the last character of Unicode', LAST_CHARACTER],
    ['the last character after a lone surrogate', `${LONE}${LAST_CHARACTER}`],
  ])('finds the same pairs whether or not the engine searches, with %s', (_name, mark) => {
    const marked = MARKED.replaceAll(LONE, mark);
    const source = `${FIXTURE}\n\n${marked}\n\n${marked.replace('markLeft', 'markRight')}`;
    const units = javascriptUnits(source, { file: 'copies.js' });
    const found = findNearDuplicates(units);
    const inNode = withJavascriptOracle(() => findNearDuplicates(units));

    expect(found).toEqual(inNode);
    expect(found.map(({ units: pair }) => pair)).toEqual([
      ['copies.js#addWeights', 'copies.js#sumWeights'],
      ['copies.js#alignBottom', 'copies.js#alignTop'],
      ['copies.js#jwkMiddleware', 'copies.js#jwtMiddleware'],
      ['copies.js#markLeft', 'copies.js#markRight'],
      ['copies.js#readUri', 'copies.js#readUrl'],
    ]);
  });

  it('finds nothing and leaves a notice without the engine when the caller takes notices', async () => {
    const units = javascriptUnits(FIXTURE, { file: 'copies.js' });
    const environment = { NITPICKER_ENGINE: 'off' };
    const { value, runNotes } = await withEngineNotices(() =>
      Promise.resolve(findNearDuplicates(units, { environment, withoutEngine: 'notice' })),
    );

    expect([value, runNotes.map(({ message }) => message.split(':')[0])]).toEqual([
      [],
      ['The near-duplicate check did not run'],
    ]);
  });

  it('finds nothing and leaves a notice when the near-duplicate engine is switched off', async () => {
    const units = javascriptUnits(FIXTURE, { file: 'copies.js' });
    const environment = { ...process.env, NITPICKER_NEAR_DUPLICATE_ENGINE: 'off' };
    const { value, runNotes } = await withEngineNotices(() =>
      Promise.resolve(findNearDuplicates(units, { environment, withoutEngine: 'notice' })),
    );

    expect([value, runNotes.map(({ message }) => message.split(': ')[1])]).toEqual([
      [],
      [
        'the near-duplicate engine is off (NITPICKER_NEAR_DUPLICATE_ENGINE=off). nitpicker does not start the JavaScript near-duplicate search in their place; install or fix the engine to check them.',
      ],
    ]);
  });

  it('turns an engine that fails into a failure notice when the caller takes notices', async () => {
    const units = javascriptUnits(FIXTURE, { file: 'copies.js' });
    const environment = { NITPICKER_ENGINE: process.execPath };
    const { value, failures } = await withEngineNotices(() =>
      Promise.resolve(findNearDuplicates(units, { environment, withoutEngine: 'notice' })),
    );

    expect([value, failures.map(({ rule, identity }) => [rule, identity])]).toEqual([
      [],
      [['engine-unavailable', 'engine-unavailable:near-duplicate-search']],
    ]);
  });

  it('keeps the JavaScript search without the engine for a caller that takes no notices', () => {
    const units = javascriptUnits(FIXTURE, { file: 'copies.js' });

    expect(findNearDuplicates(units, { environment: { NITPICKER_ENGINE: 'off' } })).toEqual(
      withJavascriptOracle(() => findNearDuplicates(units)),
    );
  });

  describe('with an engine that answers the search', () => {
    const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-near-test-'));
    const binary = path.join(folder, 'engine');

    beforeAll(() => {
      writeFileSync(binary, `#!${process.execPath}\n${ENGINE_SCRIPT}\n`);
      chmodSync(binary, 0o755);
    });

    afterAll(() => {
      rmSync(folder, { recursive: true, force: true });
    });

    it('proves the pairs the answer lists, on the trees the answer carries', () => {
      const units = javascriptUnits(FIXTURE, { file: 'copies.js' });
      const found = findNearDuplicates(units, { environment: { NITPICKER_ENGINE: binary } });

      expect(summary(found).map(({ verdict, units: pair }) => [verdict, ...pair])).toEqual([
        ['parameterizable', 'copies.js#alignBottom', 'copies.js#alignTop'],
        ['partial-run', 'copies.js#jwkMiddleware', 'copies.js#jwtMiddleware'],
      ]);
    });
  });
});
