import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { rustRuleFindings, type EngineRun } from './engine-rules.mts';
import type { RustContext, RustSource } from '../rust-types.mts';

const folders: string[] = [];

afterEach(() => {
  for (const folder of folders.splice(0)) {
    rmSync(folder, { recursive: true, force: true });
  }
});

function context(engine: string): RustContext {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-rust-rules-'));
  folders.push(root);
  return {
    projectRoot: root,
    environment: { NITPICKER_ENGINE: engine },
    timeoutMs: 1000,
    targetDirectory: path.join(root, 'target'),
    snapshot: 'head',
  };
}

const LIB: RustSource = {
  path: 'src/lib.rs',
  text: 'fn cut(text: &str, at: usize) -> &str {\n    &text[at..]\n}\n#[cfg(test)]\nmod tests {}\n',
  test: false,
  testLines: [[4, 5]],
};
const TESTS: RustSource = { path: 'tests/cut.rs', text: 'fn t() {}\n', test: true, testLines: [] };

function reporting(
  findings: readonly unknown[],
  calls: string[][],
  handBacks: readonly unknown[] = [],
): EngineRun {
  return (argumentList) => {
    calls.push([...argumentList]);
    const list = argumentList[argumentList.indexOf('--files') + 1] ?? '';
    calls.push(readFileSync(list, 'utf8').trim().split('\n'));
    writeFileSync(
      argumentList[argumentList.indexOf('--out') + 1] ?? '',
      JSON.stringify({ schemaVersion: 1, findings, handBacks }),
    );
    return { status: 0, stderr: '' };
  };
}

describe('rustRuleFindings', () => {
  it('runs the engine on the production sources and reports its findings as rust-rules', () => {
    const calls: string[][] = [];
    const given = context(process.execPath);
    const found = [
      {
        file: 'src/lib.rs',
        rule: 'no-unchecked-byte-slice',
        line: 2,
        column: 6,
        message: 'Sliced.',
      },
      {
        file: 'src/lib.rs',
        rule: 'no-unchecked-byte-slice',
        line: 5,
        column: 1,
        message: 'In tests.',
      },
    ];
    const rows = rustRuleFindings(given, [LIB, TESTS], reporting(found, calls));

    expect(calls[0]?.slice(0, 2)).toEqual(['rust', '--files']);
    expect(calls[0]?.[3]).toBe('--rules');
    expect(calls[0]?.[4]?.split(',')).toContain('no-unchecked-byte-slice');
    expect(calls[1]).toEqual([`${path.join(given.projectRoot, 'src/lib.rs')}\tsrc/lib.rs`]);
    expect(
      rows.map(({ tool, rule, path: file, location }) => [tool, rule, file, location]),
    ).toEqual([['rust-rules', 'no-unchecked-byte-slice', 'src/lib.rs', { line: 2, column: 6 }]]);
    expect(rows[0]?.message).toMatch(/^Sliced\. If the code is right as it is/u);
    expect(rows[0]?.identity).toMatch(/:occurrence:1$/u);
  });

  it('does not run without the engine, and fails the step when the engine fails', () => {
    const never: EngineRun = () => {
      throw new Error('ran');
    };

    expect(rustRuleFindings(context('off'), [LIB], never)).toEqual([]);
    expect(() =>
      rustRuleFindings(context(process.execPath), [LIB], () => ({ status: 2, stderr: 'broken\n' })),
    ).toThrow('the Rust rules did not run: broken');
    expect(() =>
      rustRuleFindings(context(process.execPath), [LIB], () => ({ status: undefined, stderr: '' })),
    ).toThrow('the engine did not start or timed out');
  });

  it('fails the step for a file the engine handed back, and for a missing report', () => {
    const handedBack = [{ file: 'src/lib.rs', rules: ['*'], reason: 'unparsed' }];

    expect(() =>
      rustRuleFindings(context(process.execPath), [LIB], reporting([], [], handedBack)),
    ).toThrow('the Rust rules could not check src/lib.rs (unparsed)');
    expect(() =>
      rustRuleFindings(context(process.execPath), [LIB], () => ({ status: 0, stderr: '' })),
    ).toThrow('the engine wrote no report');
  });
});
