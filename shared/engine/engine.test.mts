import { existsSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { engineCandidates, engineReadsJdk, findEngine } from './engine-binary.mts';
import {
  engineFindingOf,
  engineFindings,
  engineTrace,
  fallbackLines,
  OUTSIDE_PROJECT,
  parsedFiles,
  readEngineLines,
  readEngineLinesSync,
  traceArguments,
  traceLines,
  typedFiles,
} from './engine-rows.mts';
import {
  engineLaunch,
  runEngine,
  runEngineSync,
  startEngine,
  type EngineLaunch,
  type EngineStart,
} from './engine-run.mts';

const ENGINE_WAIT_MS = 60_000;
const HUNG_ENGINE_MS = 3000;
const QUIET_MS = 300;
const LATE_DEADLINE_MS = 1000;
const LATE_WAIT_MS = 800;
const LATE_ENGINE_MS = 1300;
// How long a loaded machine may take to start the nested node processes of a test, in polls.
const STARTUP_POLLS = 80;
const NOT_FINISHED = { status: undefined, stdout: '', stderr: 'the engine did not finish' };
const ENGINE_RUN = new URL('engine-run.mts', import.meta.url).href;
const SETSID = '/usr/bin/setsid';

function pause(milliseconds: number): void {
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, milliseconds);
}

function sizeOf(file: string): number {
  return existsSync(file) ? statSync(file).size : 0;
}

function ticking(ticks: string): string {
  return `setInterval(() => require("fs").appendFileSync(${JSON.stringify(ticks)}, "."), 20);`;
}

// An engine that never ends; with `childTicks` it also starts a child of its own that never ends.
function hungEngineScript(ticks: string, childTicks?: string): string {
  const child = `require("child_process").spawn(process.execPath, ["-e", ${JSON.stringify(ticking(childTicks ?? ''))}], { stdio: "ignore" });`;
  return (childTicks === undefined ? '' : child) + ticking(ticks);
}

// Polls `isDone` up to `polls` times, QUIET_MS / 3 apart; true when it held.
function waitedFor(isDone: () => boolean, polls: number): boolean {
  return Array.from({ length: polls }).some(() => {
    if (isDone()) {
      return true;
    }
    pause(QUIET_MS / 3);
    return false;
  });
}

// True when `file` stops growing within `polls` reads QUIET_MS apart.
function stopsGrowing(file: string, polls: number): boolean {
  const sizes = [sizeOf(file)];
  return waitedFor(() => {
    pause(QUIET_MS);
    sizes.unshift(sizeOf(file));
    return sizes[0] === sizes[1];
  }, polls);
}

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

  it('counts the deadline from the start, so a wait that begins late gets no extra time', () => {
    // Counted from the wait, the deadline would fall after the engine ends and report its status.
    const script = `setTimeout(() => process.exit(0), ${String(LATE_ENGINE_MS)})`;
    const wait = startEngine(['-e', script], {
      binary: node,
      environment: { ...process.env },
      timeoutMs: LATE_DEADLINE_MS,
    });
    pause(LATE_WAIT_MS);

    expect(wait()).toEqual(NOT_FINISHED);
  });

  it('kills an engine still running at the deadline while its caller waits', () => {
    const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-hung-'));
    const ticks = path.join(directory, 'ticks');
    try {
      const wait = startEngine(['-e', hungEngineScript(ticks)], {
        binary: node,
        environment: { ...process.env },
        timeoutMs: HUNG_ENGINE_MS,
      });

      expect(wait()).toEqual(NOT_FINISHED);
      expect(sizeOf(ticks)).toBeGreaterThan(0);
      expect(stopsGrowing(ticks, 2)).toBe(true);
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
  });

  it('ends a hung engine at its deadline by itself when the caller never waits for it', () => {
    const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-orphan-'));
    const ticks = path.join(directory, 'ticks');
    try {
      const wait = startEngine(['-e', hungEngineScript(ticks)], {
        binary: node,
        environment: { ...process.env },
        timeoutMs: HUNG_ENGINE_MS,
      });

      expect(waitedFor(() => sizeOf(ticks) > 0, STARTUP_POLLS)).toBe(true);
      expect(stopsGrowing(ticks, HUNG_ENGINE_MS / QUIET_MS + 5)).toBe(true);
      expect(wait()).toEqual(NOT_FINISHED);
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
  });

  it.skipIf(!existsSync(SETSID))(
    "keeps helper and engine in the caller's process group, so killing that group ends them all",
    () => {
      const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-group-'));
      const ticks = path.join(directory, 'engine');
      const childTicks = path.join(directory, 'child');
      const callerPid = path.join(directory, 'pid');
      const caller = [
        `import { startEngine } from ${JSON.stringify(ENGINE_RUN)};`,
        `import { writeFileSync } from "node:fs";`,
        `writeFileSync(${JSON.stringify(callerPid)}, String(process.pid));`,
        `startEngine(["-e", ${JSON.stringify(hungEngineScript(ticks, childTicks))}], { binary: process.execPath, environment: process.env, timeoutMs: ${String(ENGINE_WAIT_MS)} });`,
        'setInterval(() => undefined, 1000);',
      ].join(' ');
      const environment = { ...process.env };
      const options = { binary: SETSID, environment, timeoutMs: ENGINE_WAIT_MS };
      const outer = startEngine([node, '--input-type=module', '-e', caller], options);
      try {
        const running = waitedFor(() => sizeOf(childTicks) > 0, STARTUP_POLLS);
        process.kill(-Number(readFileSync(callerPid, 'utf8')), 'SIGKILL');
        outer();

        expect(running).toBe(true);
        expect(stopsGrowing(ticks, 2)).toBe(true);
        expect(stopsGrowing(childTicks, 2)).toBe(true);
      } finally {
        rmSync(directory, { recursive: true, force: true });
      }
    },
  );

  it('kills a helper that misses its own deadline once the grace after it has passed', () => {
    const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-stuck-'));
    const ticks = path.join(directory, 'helper');
    const preload = path.join(directory, 'stuck.cjs');
    writeFileSync(
      preload,
      `for (;;) { require("fs").appendFileSync(${JSON.stringify(ticks)}, "."); Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 20); }`,
    );
    try {
      const wait = startEngine(['-e', ''], {
        binary: node,
        environment: { ...process.env, NODE_OPTIONS: `--require ${JSON.stringify(preload)}` },
        timeoutMs: QUIET_MS,
      });

      expect(wait()).toEqual(NOT_FINISHED);
      expect(sizeOf(ticks)).toBeGreaterThan(0);
      expect(stopsGrowing(ticks, 2)).toBe(true);
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
  });

  it('starts the engine the hooks ask for: a given launch, a blocking run, or the engine itself', () => {
    const options = { binary: node, environment: { ...process.env } };
    const ran: string[] = [];
    const run: EngineStart = (argumentList) => {
      ran.push(argumentList.join(' '));
      return { status: 0, stdout: '', stderr: '' };
    };
    const launch: EngineLaunch = () => () => ({ status: 7, stdout: '', stderr: '' });
    const script = 'process.stderr.write("why"); process.exit(3)';
    const failed = { status: 3, stdout: '', stderr: 'why' };

    expect(engineLaunch({ launch, run }, 'detached')).toBe(launch);
    const blocking = engineLaunch({ run }, 'detached')(['set'], options);
    expect(ran).toStrictEqual(['set']);
    expect(blocking().status).toBe(0);
    expect(engineLaunch({}, 'detached')(['-e', script], options)()).toEqual(failed);
    expect(engineLaunch({}, 'blocking')(['-e', script], options)()).toEqual(failed);
  });

  it('reports no engine when there is no binary to run', async () => {
    const notAvailable = {
      status: undefined,
      stdout: '',
      stderr: 'nitpicker-engine is not available for this platform',
    };

    expect(runEngineSync([], { binary: undefined })).toEqual(notAvailable);
    expect(await runEngine([], { binary: undefined })).toEqual(notAvailable);
  });

  it('reports a run killed by a signal as one without status', () => {
    const script = 'process.kill(process.pid, "SIGKILL")';

    expect(runEngineSync(['-e', script], { binary: node })).toEqual({
      status: undefined,
      stdout: '',
      stderr: 'killed by SIGKILL\n',
    });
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

  it('reads a row of an engine finding from an object, and blanks anything else', () => {
    expect(engineFindingOf({ file: 'a.ts', rule: 'r', line: 2, column: 3, message: 'm' })).toEqual({
      file: 'a.ts',
      rule: 'r',
      line: 2,
      column: 3,
      message: 'm',
    });
    expect(engineFindingOf(undefined)).toEqual({
      file: 'undefined',
      rule: 'undefined',
      line: Number.NaN,
      column: Number.NaN,
      message: 'undefined',
    });
  });

  it('keeps the end of a finding object when it has one', () => {
    expect(
      engineFindingOf({
        file: 'A.java',
        rule: 'custom/r',
        line: 2,
        column: 3,
        endLine: 4,
        endColumn: 6,
        message: 'm',
      }),
    ).toEqual({
      file: 'A.java',
      rule: 'custom/r',
      line: 2,
      column: 3,
      message: 'm',
      end: { line: 4, column: 6 },
    });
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

  it('reads JSON lines of a file that ends with a line break', () => {
    const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-lines-'));
    const file = path.join(directory, 'facts.jsonl');
    writeFileSync(file, '{"file":"a.ts"}\n');
    const values = [...readEngineLinesSync(file, parsedLine)];
    rmSync(directory, { recursive: true });
    expect(values).toEqual([{ file: 'a.ts' }]);
  });
});

describe('tracing the files that fall back to ESLint', () => {
  const findings = [
    { file: 'a.ts', rule: '!parse', line: 1, column: 1, message: 'the parser gave up' },
    { file: 'b.ts', rule: '!types', line: 1, column: 1, message: OUTSIDE_PROJECT },
    { file: 'c.ts', rule: 'some-rule', line: 3, column: 1, message: 'a finding' },
  ];

  it('names one line per marker row and skips the findings of rules', () => {
    expect(fallbackLines(findings)).toEqual([
      'nitpicker: a.ts falls back to ESLint (!parse): the parser gave up\n',
      'nitpicker: b.ts falls back to ESLint (!types): the file is not in the TypeScript project\n',
    ]);
    expect(fallbackLines(findings, () => true)[1]).toBe(
      'nitpicker: b.ts is not in the TypeScript project, so no rule that cannot answer without types runs on it\n',
    );
  });

  it('counts a file outside the project as typed when it is answered there', () => {
    const handedBack = {
      file: 'd.ts',
      rule: '!types',
      line: 1,
      column: 1,
      message: 'the compiler gave up',
    };

    const files = ['a.ts', 'b.ts', 'c.ts', 'd.ts'];

    expect(typedFiles(files, [...findings, handedBack], () => true)).toEqual(['b.ts', 'c.ts']);
    expect(typedFiles(files, [...findings, handedBack], () => false)).toEqual(['c.ts']);
  });

  it('names a file outside the project in the words of the engine', () => {
    const source = readFileSync(
      new URL('../../engine/src/typescript/rules/mod.rs', import.meta.url),
      'utf8',
    );

    expect(
      source
        .split('\n')
        .filter((line) => line.includes(`"${OUTSIDE_PROJECT}"`))
        .map((line) => line.trim()),
    ).toEqual([`let mut rows = unparsed(display, "!types", "${OUTSIDE_PROJECT}");`]);
  });

  it('gives the writer only when the trace variable is set', () => {
    function write(): void {}

    expect([engineTrace({ NITPICKER_ENGINE_TRACE: '1' }, write), engineTrace({}, write)]).toEqual([
      write,
      undefined,
    ]);
  });

  it('asks the engine to trace its passes only when the trace variable is set', () => {
    expect([traceArguments({ NITPICKER_ENGINE_TRACE: '1' }), traceArguments({})]).toEqual([
      ['--debug', 'trace'],
      [],
    ]);
  });

  it('hands each line to the trace when there is one and drops them when there is none', () => {
    const written: string[] = [];
    traceLines((line) => written.push(line), ['a\n', 'b\n']);
    traceLines(undefined, ['c\n']);

    expect(written).toEqual(['a\n', 'b\n']);
  });
});
