import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import type { EngineLaunch } from '../../../../shared/engine/engine-run.mts';
import { moduleLaunch } from '../../../../shared/engine/module/module-launch.mts';
import {
  runStepsTogether,
  type EngineSteps,
} from '../../../../shared/engine/module/engine-steps.mts';
import { gatheredSets, runSets, type SetOutcome } from './engine-sets.mts';
import {
  argumentFilesToCompile,
  errorProneOnEngine,
  errorProneSetSteps,
  writeSetOutcomes,
} from './errorprone-engine.mts';
import { messagesOf, recordsOf, setsIn, type Sets } from '../test-support/errorprone-layout.mts';

const projectWith = useTempProjects('nitpicker-errorprone-sets-');
const ENVIRONMENT = { NITPICKER_ENGINE: process.execPath };
const HANDED_BACK = { status: 3, reason: 'cannot answer' };

function setsOf(names: readonly string[]): Sets {
  return setsIn(projectWith({}), names);
}

function setOf(out: string): string {
  return path.basename(out).split('.')[0] ?? '';
}

// Another family of the module with the same build-wide settings as the Error Prone calls.
function* beside(javaHome: string, out: string): EngineSteps<number | undefined> {
  const ran = yield {
    argumentList: ['java', '--synthetic-parameter-names', '--jdk', javaHome, '--out', out],
    binary: path.resolve(process.execPath),
    environment: ENVIRONMENT,
  };
  return ran.status;
}

// A java-module process that writes a row per Error Prone set and hands back the family of `back`.
function moduleProcess(source: string, back: string, requests: unknown[]): EngineLaunch {
  return (argumentList) => () => {
    const request = parseJson(readFileSync(argumentList.at(-1) ?? '', 'utf8'));
    requests.push(request);
    const families = listOf(fieldOf(request, 'families'));
    const stopped = families.flatMap((family) => {
      const out = textOf(listOf(fieldOf(family, 'arguments')).at(-1));
      const set = setOf(out);
      const message = `[SystemOut] ${set}`;
      const row = { file: source, rule: 'SystemOut', line: 3, column: 24, message };
      writeFileSync(out, JSON.stringify({ findings: [row] }));
      if (set !== back) {
        return [];
      }
      return [{ ...HANDED_BACK, name: fieldOf(family, 'name'), command: 'java' }];
    });
    writeFileSync(textOf(fieldOf(request, 'handBack')), JSON.stringify({ families: stopped }));
    return { status: 0, stdout: '', stderr: '' };
  };
}

describe('Error Prone source sets as engine steps', () => {
  it('sends every source set to the round of the other families, in one java-module process', () => {
    const { root, plan, source } = setsOf(['main', 'test']);
    const requests: unknown[] = [];
    const gathered: (readonly SetOutcome[])[] = [];
    const sets = errorProneSetSteps(plan, ENVIRONMENT) ?? [];
    const families = [
      beside(plan.javaHome, path.join(root, 'other.json')),
      ...gatheredSets(sets, (outcomes) => {
        gathered.push(outcomes);
        writeSetOutcomes(plan, outcomes);
      }),
    ];

    const outcomes = runStepsTogether(families, {
      launch: moduleLaunch(moduleProcess(source, 'none', requests)),
    });

    expect(outcomes).toStrictEqual([
      { ok: true, value: 0 },
      { ok: true, value: undefined },
      { ok: true, value: undefined },
    ]);
    const sent = listOf(fieldOf(requests[0], 'families'));
    const commands = sent.map((family) => fieldOf(family, 'command'));
    expect(requests).toHaveLength(1);
    expect(commands).toStrictEqual(['java', 'java', 'java']);
    expect(gathered).toHaveLength(1);
    expect(messagesOf(plan)).toStrictEqual(['[SystemOut] main', '[SystemOut] test']);
    expect(argumentFilesToCompile(plan.argumentFiles)).toStrictEqual([]);
  });

  it('leaves a set the engine hands back to Error Prone, and only that set', () => {
    const { plan, source } = setsOf(['main', 'test', 'integration']);
    const [, test] = plan.argumentFiles;
    const sets = errorProneSetSteps(plan, ENVIRONMENT) ?? [];
    const compiled: string[][] = [];
    const families = gatheredSets(sets, (outcomes) => {
      writeSetOutcomes(plan, outcomes);
      compiled.push(argumentFilesToCompile(plan.argumentFiles));
    });

    runStepsTogether(families, { launch: moduleLaunch(moduleProcess(source, 'test', [])) });

    expect(compiled).toStrictEqual([[test]]);
    expect(recordsOf(plan)).toStrictEqual([
      ['main', 'none'],
      ['test', 'whole'],
      ['integration', 'none'],
    ]);
    expect(messagesOf(plan)).toStrictEqual(['[SystemOut] main', '[SystemOut] integration']);
  });

  it('records a set whole when its call cannot start, and the other sets still report', () => {
    const { plan, source } = setsOf(['main', 'test']);
    const launch: EngineLaunch = (argumentList) => {
      const out = argumentList.at(-1) ?? '';
      if (setOf(out) === 'test') {
        throw new Error('no process');
      }
      const message = '[SystemOut] main';
      const row = { file: source, rule: 'SystemOut', line: 3, column: 24, message };
      writeFileSync(out, JSON.stringify({ findings: [row] }));
      return () => ({ status: 0, stdout: '', stderr: '' });
    };

    errorProneOnEngine(plan, ENVIRONMENT, { launch, cpus: 8 });

    expect(recordsOf(plan)).toStrictEqual([
      ['main', 'none'],
      ['test', 'whole'],
    ]);
    expect(messagesOf(plan)).toStrictEqual(['[SystemOut] main']);
  });

  it('runs each later call of a set to its end before the set reports', () => {
    function* twice(): EngineSteps<(number | undefined)[]> {
      const first = yield { argumentList: ['a'], binary: '/engine', environment: {} };
      const second = yield { argumentList: ['bb'], binary: '/engine', environment: {} };
      return [first.status, second.status];
    }
    const launch: EngineLaunch = (argumentList) => () => ({
      status: argumentList.join('').length,
      stdout: '',
      stderr: '',
    });

    expect(runSets([twice()], { launch, width: 1 })).toStrictEqual([[1, 2]]);
  });

  it('gives no sets one family that only hands on, with no engine call', () => {
    const gathered: (readonly SetOutcome[])[] = [];
    const launch: EngineLaunch = () => {
      throw new Error('no call expected');
    };

    const outcomes = runStepsTogether(
      gatheredSets([], (sets) => {
        gathered.push(sets);
      }),
      { launch },
    );

    expect(outcomes).toStrictEqual([{ ok: true, value: undefined }]);
    expect(gathered).toStrictEqual([[]]);
  });
});
