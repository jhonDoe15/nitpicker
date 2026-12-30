import { isUnanswered, UNANSWERED } from '../../../../../shared/engine/notices/notice-scope.mts';
import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { engineMetrics } from './engine-metrics.mts';
import { engineReuseFacts } from './engine-reuse.mts';

function answered<Value>(value: Value | typeof UNANSWERED | undefined): Value | undefined {
  return isUnanswered(value) ? undefined : value;
}

const SWITCH = 'NITPICKER_STRUCTURE_ENGINE';
const FUNCTION_ROW = { source: 'a.ts', function: 'f', parameters: 1 };
const CLASS_ROW = { source: 'b.ts', class: 'C', members: 1, methods: 1 };
const LISTED = ['a.ts', 'b.ts', 'c.ts'].map((display) => ({ path: `/src/${display}`, display }));

let folder: string;

beforeAll(() => {
  folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-structure-stub-'));
});

afterAll(() => {
  rmSync(folder, { recursive: true, force: true });
});

function environmentWriting(output: string, extra: Readonly<Record<string, string>> = {}) {
  const binary = path.join(mkdtempSync(path.join(folder, 'engine-')), 'engine');
  writeFileSync(
    binary,
    `#!${process.execPath}\nconst out = process.argv[process.argv.indexOf('--out') + 1];\nrequire('node:fs').writeFileSync(out, ${JSON.stringify(output)});\n`,
  );
  chmodSync(binary, 0o755);
  return { NITPICKER_ENGINE: binary, ...extra };
}

function analysisWith(extra: object): string {
  return JSON.stringify({
    summary: { lines: 9 },
    functions: [FUNCTION_ROW],
    classes: [CLASS_ROW],
    ...extra,
  });
}

function shapeOf(display: string, output: string) {
  const analysis = answered(engineMetrics(LISTED, environmentWriting(output)))?.analysisOf(display);
  return (
    analysis && {
      functions: analysis.functions.map(({ source }) => source),
      classes: analysis.classes.map(({ source }) => source),
    }
  );
}

describe('structure facts from a stub engine', () => {
  it('reads the files the engine handed back, or else the ones it could not parse', () => {
    const handedBack = analysisWith({
      handBacks: [{ file: 'a.ts' }],
      unparsed: [{ file: 'b.ts' }],
    });
    const unparsed = analysisWith({ unparsed: [{ file: 'a.ts' }] });

    expect(shapeOf('a.ts', handedBack)).toBeUndefined();
    expect(shapeOf('b.ts', handedBack)).toEqual({ functions: [], classes: ['b.ts'] });
    expect(shapeOf('a.ts', unparsed)).toBeUndefined();
    expect(shapeOf('b.ts', unparsed)).toEqual({ functions: [], classes: ['b.ts'] });
    expect(shapeOf('a.ts', analysisWith({}))).toEqual({ functions: ['a.ts'], classes: [] });
    expect(shapeOf('c.ts', analysisWith({}))).toEqual({ functions: [], classes: [] });
    expect(shapeOf('d.ts', analysisWith({}))).toBeUndefined();
  });

  it('reports the line count of the whole analysis', () => {
    expect(answered(engineMetrics(LISTED, environmentWriting(analysisWith({}))))?.lines).toBe(9);
  });

  it('keeps the reuse facts of files the engine parsed, skipping other rows', () => {
    const rows = [
      { path: 'a.ts', definitions: [{ tokens: [] }] },
      { note: 'not a file' },
      { path: 'b.ts', unparsed: 'syntax error', definitions: [] },
    ];
    const output = rows.map((row) => `${JSON.stringify(row)}\n`).join('');
    const facts = engineReuseFacts(LISTED, environmentWriting(output), 'compact');

    expect([...(answered(facts)?.keys() ?? [])]).toEqual(['a.ts']);
  });

  it('refuses facts from an engine older than this nitpicker', () => {
    const output = `${JSON.stringify({ path: 'a.ts', definitions: [{ name: 'f' }] })}\n`;

    expect(engineReuseFacts(LISTED, environmentWriting(output), 'compact')).toBe(UNANSWERED);
    expect(() =>
      engineReuseFacts(LISTED, environmentWriting(output, { [SWITCH]: 'required' }), 'compact'),
    ).toThrow(
      `${SWITCH}=required, but its output could not be read: TypeError: the engine is older than this nitpicker: definitions have no tokens`,
    );
  });
});
