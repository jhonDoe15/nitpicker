import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fieldOf, parseJson, textOf } from '../../values/readers.mts';
import { useTempProjects } from '../../test-support/temp-projects.mts';
import type { EngineLaunch, EngineRun } from '../engine-run.mts';
import { moduleLaunch } from './module-launch.mts';
import { BUILD_WIDE_SETTINGS, PER_REQUEST_SETTINGS } from './module-settings.mts';

const projectWith = useTempProjects('nitpicker-module-launch-');
const OPTIONS = { binary: '/engine', environment: { A: '1' } };
const DONE: EngineRun = { status: 0, stdout: '', stderr: '' };

type Call = { readonly argumentList: readonly string[]; readonly request?: unknown };

function engineOf(answer: (argumentList: readonly string[]) => EngineRun): {
  readonly launch: EngineLaunch;
  readonly calls: Call[];
  readonly events: string[];
} {
  const calls: Call[] = [];
  const events: string[] = [];
  const launch: EngineLaunch = (argumentList) => {
    const at = argumentList.indexOf('java-module');
    const file = at < 0 ? undefined : argumentList[at + 1];
    const request: unknown =
      file === undefined ? undefined : JSON.parse(readFileSync(file, 'utf8'));
    calls.push({ argumentList, request });
    events.push(`start ${String(calls.length)}`);
    const result = answer(argumentList);
    return () => {
      events.push('wait');
      return result;
    };
  };
  return { launch, calls, events };
}

function writingHandBack(
  families: readonly unknown[],
): (argumentList: readonly string[]) => EngineRun {
  return (argumentList) => {
    const file = argumentList[argumentList.indexOf('java-module') + 1] ?? '';
    const handBack = textOf(fieldOf(parseJson(readFileSync(file, 'utf8')), 'handBack'));
    writeFileSync(handBack, JSON.stringify({ command: 'java-module', families }));
    return DONE;
  };
}

const MAIN = [
  '--files',
  'main.txt',
  '--jdk',
  '/jdk',
  '--errorprone-only',
  'A',
  '--out',
  'main.json',
];
const TEST = ['--files', 'test.txt', '--jdk', '/jdk', '--test-only', '--out', 'test.json'];

describe('moduleLaunch', () => {
  it('sends the calls held until the first wait to one java-module process', () => {
    const engine = engineOf(writingHandBack([]));
    const launch = moduleLaunch(engine.launch);
    const main = launch(MAIN, OPTIONS);
    const test = launch(TEST, OPTIONS);

    expect([main(), test()]).toStrictEqual([DONE, DONE]);
    expect(engine.calls).toHaveLength(1);
    expect(engine.calls[0]?.argumentList.slice(0, 3)).toStrictEqual([
      '--jdk',
      '/jdk',
      'java-module',
    ]);
    const request = engine.calls[0]?.request;
    expect(path.basename(textOf(fieldOf(request, 'handBack')))).toBe('hand-back.json');
    expect(fieldOf(request, 'families')).toStrictEqual([
      { name: 'family-0', command: 'java', arguments: MAIN },
      { name: 'family-1', command: 'java', arguments: TEST },
    ]);
  });

  it('groups a PMD call and a custom rules call that give their own XPath file, marker and rules root', () => {
    const engine = engineOf(writingHandBack([]));
    const launch = moduleLaunch(engine.launch);
    const pmd = [
      ...['java', '/src', '--rules', '_XPath', '--xpath-rules', 'a.json'],
      ...['--suppress-marker', 'NO-MARKER', '--jdk', '/jdk', '--out', 'pmd.json'],
    ];
    const custom = [
      ...['java', '/src', '--custom-rules', '/rules', '--custom-rules-root', '/project'],
      ...['--rules', 'custom/a', '--jdk', '/jdk', '--out', 'custom.json'],
    ];
    const other = [...pmd.slice(0, 5), 'b.json', ...pmd.slice(6)];
    const calls = [launch(pmd, OPTIONS), launch(custom, OPTIONS), launch(other, OPTIONS)];

    expect(calls.map((wait) => wait())).toStrictEqual([DONE, DONE, DONE]);
    expect(engine.calls).toHaveLength(1);
    expect(engine.calls[0]?.argumentList.slice(0, 3)).toStrictEqual([
      '--jdk',
      '/jdk',
      'java-module',
    ]);
    expect(fieldOf(engine.calls[0]?.request, 'families')).toStrictEqual([
      { name: 'family-0', command: 'java', arguments: pmd.slice(1) },
      { name: 'family-1', command: 'java', arguments: custom.slice(1) },
      { name: 'family-2', command: 'java', arguments: other.slice(1) },
    ]);
  });

  it('gives a handed back family the status and reason its own call would end with', () => {
    const stopped = { name: 'family-1', command: 'java', status: 3, reason: 'cannot read X' };
    const launch = moduleLaunch(engineOf(writingHandBack([stopped])).launch);
    const main = launch(MAIN, OPTIONS);
    const test = launch(TEST, OPTIONS);

    expect(main()).toStrictEqual(DONE);
    expect(test()).toStrictEqual({ status: 3, stdout: '', stderr: 'cannot read X\n' });
  });

  it('runs each call alone when the engine cannot answer the request', () => {
    const engine = engineOf((argumentList) =>
      argumentList.includes('java-module')
        ? { status: 2, stdout: '', stderr: 'unknown command' }
        : DONE,
    );
    const notes: string[] = [];
    const launch = moduleLaunch(engine.launch, {
      log: { write: (text: string) => notes.push(text) },
    });
    const main = launch(MAIN, OPTIONS);
    const test = launch(TEST, OPTIONS);

    expect([main(), test()]).toStrictEqual([DONE, DONE]);
    expect(
      engine.calls.map(({ argumentList }) => path.basename(argumentList.at(-1) ?? '')),
    ).toStrictEqual(['request.json', 'main.json', 'test.json']);
    expect(notes).toStrictEqual([
      'nitpicker: the engine could not answer 2 calls in one process, each runs alone: unknown command\n',
    ]);
  });

  it('says the exit status when a failed request leaves no reason', () => {
    const engine = engineOf((argumentList) =>
      argumentList.includes('java-module') ? { status: 5, stdout: '', stderr: ' ' } : DONE,
    );
    const notes: string[] = [];
    const launch = moduleLaunch(engine.launch, {
      log: { write: (text: string) => notes.push(text) },
    });
    const main = launch(MAIN, OPTIONS);
    launch(TEST, OPTIONS);

    expect(main()).toStrictEqual(DONE);
    expect(notes).toStrictEqual([
      'nitpicker: the engine could not answer 2 calls in one process, each runs alone: exit status 5\n',
    ]);
  });

  it('names the command of a family that starts with one of the module commands', () => {
    const engine = engineOf(writingHandBack([]));
    const launch = moduleLaunch(engine.launch);
    const main = launch(['cpd', ...MAIN], OPTIONS);
    launch(TEST, OPTIONS);

    expect(main()).toStrictEqual(DONE);
    expect(fieldOf(engine.calls[0]?.request, 'families')).toStrictEqual([
      { name: 'family-0', command: 'cpd', arguments: MAIN },
      { name: 'family-1', command: 'java', arguments: TEST },
    ]);
  });

  it('runs each call alone, no more at once than the width, after the request process was killed', () => {
    const engine = engineOf((argumentList) =>
      argumentList.includes('java-module') ? { status: undefined, stdout: '', stderr: '' } : DONE,
    );
    const launch = moduleLaunch(engine.launch, { width: 1 });
    const main = launch(MAIN, OPTIONS);
    const test = launch(TEST, OPTIONS);

    expect([main(), test()]).toStrictEqual([DONE, DONE]);
    expect(engine.events).toStrictEqual(['start 1', 'wait', 'start 2', 'wait', 'start 3', 'wait']);
  });

  it('runs each call alone when the request ends well but leaves no hand-back file', () => {
    const engine = engineOf(() => DONE);
    const notes: string[] = [];
    const launch = moduleLaunch(engine.launch, {
      log: { write: (text: string) => notes.push(text) },
    });
    const main = launch(MAIN, OPTIONS);
    const test = launch(TEST, OPTIONS);

    expect([main(), test()]).toStrictEqual([DONE, DONE]);
    expect(engine.calls).toHaveLength(3);
    expect(notes).toStrictEqual([
      'nitpicker: the engine could not answer 2 calls in one process, each runs alone: no hand-back file\n',
    ]);
  });

  it('ends a call whose start throws as failed, and still answers the others', () => {
    const launch = moduleLaunch((argumentList) => {
      if (argumentList.includes('--test-only')) {
        throw new Error('cannot start');
      }
      return () => DONE;
    });
    const main = launch(MAIN, { ...OPTIONS, binary: '/other' });
    const test = launch(TEST, OPTIONS);

    expect([main(), test()]).toStrictEqual([
      DONE,
      { status: undefined, stdout: '', stderr: 'cannot start' },
    ]);
  });

  it('gives every family the end of a request that did not finish', () => {
    const late: EngineRun = { status: undefined, stdout: '', stderr: 'the engine did not finish' };
    const engine = engineOf(() => late);
    const launch = moduleLaunch(engine.launch);
    const main = launch(MAIN, OPTIONS);
    const test = launch(TEST, OPTIONS);

    expect([main(), test()]).toStrictEqual([late, late]);
    expect(engine.calls).toHaveLength(1);
  });

  it('groups calls that name class-file parameters differently', () => {
    const engine = engineOf(writingHandBack([]));
    const launch = moduleLaunch(engine.launch);
    const plain = [
      '--files',
      'b.txt',
      '--synthetic-parameter-names',
      '--jdk',
      '/jdk',
      '--out',
      'b',
    ];
    const main = launch(['--files', 'a.txt', '--jdk', '/jdk', '--out', 'a'], OPTIONS);
    const test = launch(plain, OPTIONS);

    expect([main(), test()]).toStrictEqual([DONE, DONE]);
    expect(engine.calls).toHaveLength(1);
    expect(engine.calls[0]?.argumentList.slice(0, 3)).toStrictEqual([
      '--jdk',
      '/jdk',
      'java-module',
    ]);
    const handBack: unknown = expect.any(String);
    expect(engine.calls[0]?.request).toStrictEqual({
      handBack,
      families: [
        {
          name: 'family-0',
          command: 'java',
          arguments: ['--files', 'a.txt', '--jdk', '/jdk', '--out', 'a'],
        },
        { name: 'family-1', command: 'java', arguments: plain },
      ],
    });
  });

  it('starts calls with other build-wide settings alone, all before the first wait', () => {
    const engine = engineOf(() => DONE);
    const launch = moduleLaunch(engine.launch);
    const main = launch(MAIN, OPTIONS);
    const test = launch([...TEST, '--spotbugs-exact'], OPTIONS);

    expect([main(), test()]).toStrictEqual([DONE, DONE]);
    expect(engine.calls.map(({ request }) => request)).toStrictEqual([undefined, undefined]);
    expect(engine.events).toStrictEqual(['start 1', 'start 2', 'wait', 'wait']);
  });

  it('groups a call that leaves the JDK out with calls that name the JDK the environment gives', () => {
    const handBack = writingHandBack([]);
    const engine = engineOf((argumentList) =>
      argumentList.includes('java-module') ? handBack(argumentList) : DONE,
    );
    const launch = moduleLaunch(engine.launch);
    const environment = { JAVA_HOME: '/jdk' };
    const named = launch(['--files', 'a.txt', '--jdk', '/jdk', '--out', 'a.json'], {
      ...OPTIONS,
      environment,
    });
    const left = launch(['--files', 'b.txt', '--out', 'b.json'], { ...OPTIONS, environment });
    const other = launch(['--files', 'c.txt', '--jdk', '/other', '--out', 'c.json'], {
      ...OPTIONS,
      environment,
    });

    expect([named(), left(), other()]).toStrictEqual([DONE, DONE, DONE]);
    expect(engine.calls.map(({ argumentList }) => argumentList.slice(0, 3))).toStrictEqual([
      ['--jdk', '/jdk', 'java-module'],
      ['--files', 'c.txt', '--jdk'],
    ]);
  });

  it('leaves an empty JAVA_HOME alone', () => {
    const handBack = writingHandBack([]);
    const engine = engineOf((argumentList) =>
      argumentList.includes('java-module') ? handBack(argumentList) : DONE,
    );
    const launch = moduleLaunch(engine.launch);
    const environment = { JAVA_HOME: '' };
    const calls = [
      launch(['--files', 'a.txt', '--out', 'a.json'], { ...OPTIONS, environment }),
      launch(['--files', 'b.txt', '--out', 'b.json'], { ...OPTIONS, environment }),
    ];

    expect(calls.map((wait) => wait())).toStrictEqual([DONE, DONE]);
    expect(engine.calls.map(({ argumentList }) => argumentList.slice(0, 1))).toStrictEqual([
      ['java-module'],
    ]);
  });

  it('starts at once, alone, a call that cannot be a family', () => {
    const root = projectWith({
      'wide.json': JSON.stringify({ jdk: '/jdk' }),
      'own.json': '{"main-roots":"src"}',
    });
    const engine = engineOf(() => DONE);
    const launch = moduleLaunch(engine.launch);
    launch(['effects', 'plan.json'], OPTIONS);
    launch([], OPTIONS);
    launch([...MAIN, '--debug', 'trace'], OPTIONS);
    launch([...MAIN, '--run', path.join(root, 'wide.json')], OPTIONS);
    const held = launch([...MAIN, '--run', path.join(root, 'own.json')], OPTIONS);

    expect(engine.calls).toHaveLength(4);
    held();
    expect(engine.calls).toHaveLength(5);
  });

  it('keeps its lists of settings in step with the engine', () => {
    const settings = readFileSync(
      new URL('../../../engine/src/engine/settings.rs', import.meta.url),
      'utf8',
    );
    const request = readFileSync(
      new URL('../../../engine/src/engine/request/mod.rs', import.meta.url),
      'utf8',
    );
    const listed = request.slice(
      request.indexOf('PER_REQUEST'),
      request.indexOf('];', request.indexOf('PER_REQUEST')),
    );
    const perRequest = [...listed.matchAll(/"(--[a-z-]+)"/gu)].map(([, flag]) => flag);
    const all = [...settings.matchAll(/setting\(\s*"(--[a-z-]+)",\s*(None|Some)/gu)].map(
      ([, flag, value]) => [flag ?? '', value === 'Some'] as const,
    );

    const ofRequest = new Set(perRequest);

    expect(new Map(all.filter(([flag]) => ofRequest.has(flag)))).toStrictEqual(
      PER_REQUEST_SETTINGS,
    );
    expect(new Map(all.filter(([flag]) => !ofRequest.has(flag)))).toStrictEqual(
      BUILD_WIDE_SETTINGS,
    );
  });
});
