import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { fieldOf, parseJson, textOf } from '../../../values/readers.mts';
import { useTempProjects } from '../../../test-support/temp-projects.mts';
import type { EngineLaunch, EngineRun } from '../../engine-run.mts';
import { runSteps, runStepsTogether, type EngineSteps } from '../engine-steps.mts';
import { buildCallLaunch, moduleLaunch } from '../module-launch.mts';
import { openBuildSessions, stopSessions } from './build-sessions.mts';
import { SESSIONS_VARIABLE } from './session-launch.mts';
import { fakeSessionEngine } from './test-support/fake-session-engine.mts';

const projectWith = useTempProjects('nitpicker-session-calls-');
const DONE: EngineRun = { status: 0, stdout: '', stderr: '' };
const CALL = ['--files', 'main.txt', '--rules', '_SpotBugs', '--jdk', '/jdk', '--out', 'a.json'];

type Call = { readonly argumentList: readonly string[]; readonly families: unknown };

function engine(handedBack: readonly unknown[] = []): { launch: EngineLaunch; calls: Call[] } {
  const calls: Call[] = [];
  const launch: EngineLaunch = (argumentList) => {
    const file = argumentList.includes('java-module') ? (argumentList.at(-1) ?? '') : undefined;
    const request = file === undefined ? undefined : parseJson(readFileSync(file, 'utf8'));
    calls.push({ argumentList, families: fieldOf(request, 'families') });
    if (request !== undefined) {
      writeFileSync(textOf(fieldOf(request, 'handBack')), JSON.stringify({ families: handedBack }));
    }
    return () => DONE;
  };
  return { launch, calls };
}

describe('a call that nothing is grouped with, in a build with sessions', () => {
  const opened: string[] = [];
  afterEach(() => {
    vi.unstubAllEnvs();
    for (const directory of opened.splice(0)) {
      stopSessions(directory);
    }
  });

  function inBuild(): { binary: string; environment: Record<string, string> } {
    const { binary } = fakeSessionEngine(projectWith({ keep: '' }));
    const directory = openBuildSessions({})?.directory ?? '';
    opened.push(directory);
    vi.stubEnv(SESSIONS_VARIABLE, directory);
    return { binary, environment: {} };
  }

  it('goes to the session at once, as a request of one family', () => {
    const options = inBuild();
    const { launch, calls } = engine();

    const wait = buildCallLaunch(launch)(CALL, options);

    expect(calls).toHaveLength(1);
    expect(calls[0]?.argumentList.slice(0, 4)).toStrictEqual([
      '--jdk',
      '/jdk',
      'java-module',
      '--session',
    ]);
    expect(calls[0]?.families).toStrictEqual([
      { name: 'family-0', command: 'java', arguments: CALL },
    ]);
    expect(wait()).toStrictEqual(DONE);
    expect(wait()).toStrictEqual(DONE);
  });

  it('ends with the status and reason the session hands back', () => {
    const options = inBuild();
    const { launch } = engine([{ name: 'family-0', status: 3, reason: 'cannot read X' }]);

    expect(buildCallLaunch(launch)(CALL, options)()).toStrictEqual({
      status: 3,
      stdout: '',
      stderr: 'cannot read X\n',
    });
  });

  it('goes to the session when a module launch holds no other call of its settings', () => {
    const options = inBuild();
    const { launch, calls } = engine();

    expect(moduleLaunch(launch)(CALL, options)()).toStrictEqual(DONE);
    expect(calls[0]?.argumentList).toContain('--session');
  });

  it('takes a step with a deadline and a step run on its own to the session too', () => {
    const { binary, environment } = inBuild();
    const step = { argumentList: CALL, binary, environment };
    function* one(timeoutMs?: number): EngineSteps<EngineRun> {
      return yield { ...step, timeoutMs };
    }
    const together = runStepsTogether([one(60_000)], { launch: engine().launch });

    expect(together).toStrictEqual([{ ok: true, value: DONE }]);
    expect(runSteps(one(60_000))).toStrictEqual(DONE);
    expect(runSteps(one())).toStrictEqual(DONE);
    const log = readFileSync(path.join(path.dirname(binary), 'engine.log'), 'utf8').split('\n');
    expect(log.filter((line) => line.includes('java-module --session'))).toHaveLength(3);
  });

  it('runs as it came when it cannot be a family', () => {
    const options = inBuild();
    const { launch, calls } = engine();
    const argumentList = ['forbidden-apis', 'request.json'];

    buildCallLaunch(launch)(argumentList, options)();

    expect(calls[0]?.argumentList).toStrictEqual(argumentList);
  });

  it('runs as it came in a build without sessions', () => {
    vi.stubEnv(SESSIONS_VARIABLE, '');
    const { launch, calls } = engine();

    buildCallLaunch(launch)(CALL, { binary: '/engine', environment: {} })();

    expect(calls[0]?.argumentList).toStrictEqual(CALL);
  });
});
