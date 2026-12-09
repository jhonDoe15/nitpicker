import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { engineCandidates, engineReadsJdk, findEngine } from './engine-binary.mts';
import {
  engineFindings,
  engineTrace,
  fallbackLines,
  parsedFiles,
  readEngineLines,
  readEngineLinesSync,
  traceLines,
} from './engine-rows.mts';
import { runEngine, runEngineSync, startEngine } from './engine-run.mts';

const ENGINE_WAIT_MS = 60_000;

const parsedLine: (text: string) => unknown = JSON.parse;
const host = { platform: 'linux', arch: 'x64', root: '/package' };
const PACKAGED = '/package/engine/bin/linux-x64/nitpicker-engine';
const BUILT = '/package/engine/target/release/nitpicker-engine';

function hostWith(...present: string[]) {
  return { ...host, exists: (file: string) => present.includes(file) };
}

describe('reading the JDK classes', () => {
  it('reads them from jmods, or from lib/modules in a JDK without jmods', () => {
    const jdk = path.join('/', 'jdk');
    const holding =
      (...files: string[]) =>
      (file: string) =>
        files.includes(file);
    expect(engineReadsJdk(jdk, holding(path.join(jdk, 'jmods')))).toBe(true);
    expect(engineReadsJdk(jdk, holding(path.join(jdk, 'lib', 'modules')))).toBe(true);
    expect(engineReadsJdk(jdk, holding())).toBe(false);
  });
});

describe('finding the engine binary', () => {
  it('prefers the binary packaged for this platform over a local build', () => {
    expect(findEngine({}, hostWith(PACKAGED, BUILT))).toBe(PACKAGED);
    expect(findEngine({}, hostWith(BUILT))).toBe(BUILT);
  });

  it('reports none when no binary exists, so the caller runs the tool it replaces', () => {
    expect(findEngine({}, hostWith())).toBeUndefined();
  });

  it('takes the path the environment names, and nothing when the environment turns it off', () => {
    expect(findEngine({ NITPICKER_ENGINE: '/custom/engine' }, hostWith('/custom/engine'))).toBe(
      '/custom/engine',
    );
    expect(findEngine({ NITPICKER_ENGINE: '/custom/engine' }, hostWith(PACKAGED))).toBeUndefined();
    expect(findEngine({ NITPICKER_ENGINE: 'off' }, hostWith(PACKAGED))).toBeUndefined();
  });

  it('names the Windows binary with its extension', () => {
    const [packaged] = engineCandidates({ ...hostWith(), platform: 'win32', root: 'C:' });
    expect(packaged).toBe(path.join('C:', 'engine', 'bin', 'win32-x64', 'nitpicker-engine.exe'));
  });
});

describe('running the engine', () => {
  const node = process.execPath;

  it('returns status and both outputs without throwing on a failing run', async () => {
    const script = 'process.stdout.write("out"); process.stderr.write("why"); process.exit(3)';
    const expected = { status: 3, stdout: 'out', stderr: 'why' };
    expect(runEngineSync(['-e', script], { binary: node })).toEqual(expected);
    expect(await runEngine(['-e', script], { binary: node })).toEqual(expected);
  });

  it('lets the caller work while the engine runs, then collects status, stderr and the report', () => {
    const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-start-'));
    const marker = path.join(directory, 'marker');
    const script = `require("fs").writeFileSync(${JSON.stringify(marker)}, "x"); process.stderr.write("why"); process.exit(3)`;
    try {
      const wait = startEngine(['-e', script], {
        binary: node,
        environment: { ...process.env },
        timeoutMs: ENGINE_WAIT_MS,
      });
      expect(wait()).toEqual({ status: 3, stdout: '', stderr: 'why' });
      expect(readFileSync(marker, 'utf8')).toBe('x');
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
  });

  it('gives up on an engine that outlives the deadline, reporting it did not finish', () => {
    const wait = startEngine(['-e', 'setTimeout(() => undefined, 2000)'], {
      binary: node,
      environment: { ...process.env },
      timeoutMs: 50,
    });

    expect(wait()).toEqual({ status: undefined, stdout: '', stderr: 'the engine did not finish' });
  });

  it('reports a binary that cannot start as a run without status', async () => {
    const missing = path.join(tmpdir(), 'no-such-nitpicker-engine');
    expect(
      startEngine([], { binary: missing, environment: {}, timeoutMs: ENGINE_WAIT_MS })().status,
    ).toBeUndefined();
    expect(runEngineSync([], { binary: missing }).status).toBeUndefined();
    expect((await runEngine([], { binary: missing })).status).toBeUndefined();
  });
});

describe('reading what the engine wrote', () => {
  it('turns rows into findings and rejects anything else', () => {
    expect(engineFindings([['a.ts', 'nitpicker/x', 3, 5, 'why']])).toEqual([
      { file: 'a.ts', rule: 'nitpicker/x', line: 3, column: 5, message: 'why' },
    ]);
    expect(() => engineFindings([['a.ts', 'nitpicker/x', '3', 5, 'why']])).toThrow(TypeError);
    expect(() => engineFindings({})).toThrow(TypeError);
  });

  it.each([
    [[1, 'nitpicker/x', 3, 5, 'why']],
    [['a.ts', 2, 3, 5, 'why']],
    [['a.ts', 'nitpicker/x', 3, '5', 'why']],
    [['a.ts', 'nitpicker/x', 3, 5, 6]],
    ['a.ts'],
  ])('rejects the row %j, which is not a finding', (row) => {
    expect(() => engineFindings([row])).toThrow(
      `nitpicker-engine wrote a row that is not a finding: ${JSON.stringify(row)}`,
    );
  });

  it('reads the end and the conditions of a row', () => {
    expect(
      engineFindings([
        ['a.ts', 'nitpicker/x', 3, 5, 'why', 4, 1, [['kind', 'value'], ['bare'], []]],
      ]),
    ).toEqual([
      {
        file: 'a.ts',
        rule: 'nitpicker/x',
        line: 3,
        column: 5,
        message: 'why',
        end: { line: 4, column: 1 },
        conditions: [
          ['kind', 'value'],
          ['bare', ''],
          ['', ''],
        ],
      },
    ]);
  });

  it('keeps only the files the engine could parse', () => {
    const findings = engineFindings([
      ['a.ts', '!parse', 1, 1, ''],
      ['b.ts', 'nitpicker/x', 1, 1, 'why'],
    ]);
    expect(parsedFiles(['a.ts', 'b.ts'], findings)).toEqual(['b.ts']);
  });

  it('reads a file of JSON lines one value at a time', async () => {
    const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-lines-'));
    const file = path.join(directory, 'facts.jsonl');
    writeFileSync(file, '{"file":"a.ts"}\n\n{"file":"b.ts"}\n');
    const values: unknown[] = [];
    for await (const value of readEngineLines(file)) {
      values.push(value);
    }
    rmSync(directory, { recursive: true });
    expect(values).toEqual([{ file: 'a.ts' }, { file: 'b.ts' }]);
  });

  it('reads JSON lines without waiting, also lines longer than one read', () => {
    const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-lines-'));
    const file = path.join(directory, 'facts.jsonl');
    const long = 'é'.repeat(1_500_000);
    writeFileSync(file, `{"file":"a.ts"}\n\n{"text":"${long}"}\n{"file":"b.ts"}`);
    const values = [...readEngineLinesSync(file, parsedLine)];
    rmSync(directory, { recursive: true });
    expect(values).toEqual([{ file: 'a.ts' }, { text: long }, { file: 'b.ts' }]);
  });
});

describe('tracing the files that fall back to ESLint', () => {
  const findings = [
    { file: 'a.ts', rule: '!parse', line: 1, column: 1, message: 'the parser gave up' },
    {
      file: 'b.ts',
      rule: '!types',
      line: 1,
      column: 1,
      message: 'the file is not in the TypeScript project',
    },
    { file: 'c.ts', rule: 'some-rule', line: 3, column: 1, message: 'a finding' },
  ];

  it('names one line per marker row and skips the findings of rules', () => {
    expect(fallbackLines(findings)).toEqual([
      'nitpicker: a.ts falls back to ESLint (!parse): the parser gave up\n',
      'nitpicker: b.ts falls back to ESLint (!types): the file is not in the TypeScript project\n',
    ]);
  });

  it('gives the writer only when the trace variable is set', () => {
    function write(): void {}

    expect([engineTrace({ NITPICKER_ENGINE_TRACE: '1' }, write), engineTrace({}, write)]).toEqual([
      write,
      undefined,
    ]);
  });

  it('hands each line to the trace when there is one and drops them when there is none', () => {
    const written: string[] = [];
    traceLines((line) => written.push(line), ['a\n', 'b\n']);
    traceLines(undefined, ['c\n']);

    expect(written).toEqual(['a\n', 'b\n']);
  });
});
