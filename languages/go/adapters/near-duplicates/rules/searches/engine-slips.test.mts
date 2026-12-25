import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { sharedFactFindings } from '../../../../../../shared/rules/facts/evaluate.mts';
import { type GoParse, goParser, inPackage } from '../../test-support/parse-go.mts';

const SHOWN = /overflows for a = (?<a>-?\d+), b = (?<b>-?\d+)/u;

let parse: GoParse;
let folder: string;

beforeAll(async () => {
  parse = await goParser();
  folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-slips-'));
});

afterAll(() => {
  vi.unstubAllEnvs();
  rmSync(folder, { recursive: true, force: true });
});

function slipMessages(...lines: readonly string[]): string[] {
  const facts = { nearDuplicateUnits: parse(inPackage(...lines)) };
  return sharedFactFindings(facts, {
    language: 'go',
    analyzerName: 'facts',
    rules: ['integer-slip'],
  }).map(({ message }) => message.split('. ')[0] ?? '');
}

function engineThatAnswers(result: string): string {
  const binary = path.join(mkdtempSync(path.join(folder, 'engine-')), 'engine');
  writeFileSync(
    binary,
    `#!${process.execPath}\n` +
      `require('node:fs').writeFileSync(process.argv[6], ${JSON.stringify(JSON.stringify({ result }))});\n`,
    { mode: 0o755 },
  );
  return binary;
}

describe('integer-slip with the engine solver', () => {
  it('shows the inputs the engine found', () => {
    vi.stubEnv('NITPICKER_SOLVER_ENGINE', 'on');
    vi.stubEnv('NITPICKER_ENGINE', engineThatAnswers('name:"bound:a" = 7, name:"bound:b" = -9'));

    expect(slipMessages('func after(a, b int32) bool { return a-b > 0 }')).toEqual([
      '`a-b > 0` does not compare the operands: the subtraction overflows for a = 7, b = -9',
    ]);
  });

  it('reports nothing when the engine proves that no input breaks the check', () => {
    vi.stubEnv('NITPICKER_SOLVER_ENGINE', 'on');
    vi.stubEnv('NITPICKER_ENGINE', engineThatAnswers('none'));

    expect(slipMessages('func after(a, b int64) bool { return a-b > 0 }')).toEqual([]);
  });

  it.skipIf(findEngine(process.env) === undefined)(
    'shows inputs whose difference overflows',
    () => {
      vi.unstubAllEnvs();
      const [message = ''] = slipMessages('func after(a, b int8) bool { return a-b > 0 }');
      const { a, b } = SHOWN.exec(message)?.groups ?? {};
      const [wrapped] = new Int8Array([Number(a) - Number(b)]);

      expect(Number(wrapped) > 0).not.toBe(Number(a) > Number(b));
    },
  );
});
