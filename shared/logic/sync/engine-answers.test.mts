import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { withEngineNoticesSync } from '../../engine/notices/notice-scope.mts';
import { binary, countQuestions, name, number } from '../test-support/build.mts';
import type { DecisionQuestion } from '../typed/solver-types.mts';
import { PLAIN_OPTIONS } from './decide-sync.mts';
import { engineAnswers } from './engine-answers.mts';

const MISSING = '/nonexistent/nitpicker-engine';
const REQUIRED = { NITPICKER_SOLVER_ENGINE: 'required' };
const UNCHECKED =
  'The parts of decided-condition, shorter-condition, integer-slip and near-duplicate that need a solver did not run';

function questionsOf(label: string): DecisionQuestion[] {
  return countQuestions(label).map(([conditions, query]) => ({
    explain: false,
    conditions,
    query,
    options: PLAIN_OPTIONS,
  }));
}

function engineAt(engine: string, extra: Readonly<Record<string, string>> = {}) {
  return { NITPICKER_ENGINE: engine, ...extra };
}

let folder: string;

beforeAll(() => {
  folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-solver-stub-'));
});

afterAll(() => {
  rmSync(folder, { recursive: true, force: true });
});

function stubEngine(results: readonly unknown[], status = 0): string {
  const engine = path.join(mkdtempSync(path.join(folder, 'engine-')), 'engine');
  const lines = results.map((result) => JSON.stringify({ result })).join('\n');
  writeFileSync(
    engine,
    `#!${process.execPath}\n` +
      `require('node:fs').writeFileSync(process.argv[6], ${JSON.stringify(lines)});\n` +
      `process.exit(${String(status)});\n`,
  );
  chmodSync(engine, 0o755);
  return engine;
}

describe('engineAnswers', () => {
  it('answers each question in the order asked', () => {
    expect(engineAnswers(questionsOf('engine'))).toEqual(['false', 'true', 'open', 'false']);
  });

  it('shows a number that breaks the claim, or says that there is none', () => {
    const count = name('count');
    const claims = [binary('>', count, number('20')), binary('>', count, number('5'))];
    const conditions = [binary('===', count, number('10'))];

    expect(
      engineAnswers(
        claims.map((query) => ({ explain: true, conditions, query, options: PLAIN_OPTIONS })),
      ),
    ).toEqual(['name:"count" = 10.0', 'none']);
  });

  it('starts no engine when nothing is asked', () => {
    expect(engineAnswers([], engineAt(MISSING, REQUIRED))).toEqual([]);
  });
});

describe('engineAnswers without a working engine', () => {
  const nothing = [undefined, undefined, undefined, undefined];

  it('answers nothing and says once which checks did not run when there is no engine', () => {
    const { value, runNotes, failures } = withEngineNoticesSync(() => [
      engineAnswers(questionsOf('missing'), engineAt(MISSING)),
      engineAnswers(questionsOf('off'), engineAt('off')),
    ]);

    expect(value).toEqual([nothing, nothing]);
    expect(failures).toEqual([]);
    expect(runNotes.map(({ message }) => message.split(':')[0])).toEqual([UNCHECKED]);
  });

  it('reports an engine that fails as a tool error', () => {
    const { value, runNotes, failures } = withEngineNoticesSync(() =>
      engineAnswers(questionsOf('failing'), engineAt(stubEngine(['true'], 2))),
    );

    expect(value).toEqual(nothing);
    expect(runNotes).toEqual([]);
    expect(failures.map(({ message, classification }) => [message, classification])).toEqual([
      [
        `${UNCHECKED}: the engine failed: logic-decide ended with status 2. ` +
          'nitpicker does not start another solver in their place; install or fix the engine to check them.',
        'tool-error',
      ],
    ]);
  });

  it.each([
    ['none', [], 0],
    ['some', ['true', 'open'], 2],
    ['a number for one', ['true', 7, 'open', 'false'], 3],
    ['more', ['true', 'open', 'false', 'true', 'open'], 5],
  ])(
    'reports an engine that answers %s of the questions as a tool error',
    (_label, results, count) => {
      const environment = engineAt(stubEngine(results));
      const { value, failures } = withEngineNoticesSync(() =>
        engineAnswers(questionsOf('partial'), environment),
      );
      const said = `logic-decide ended with status 0: it answered ${String(count)} of 4 questions`;

      expect(value).toEqual(nothing);
      expect(failures).toHaveLength(1);
      expect(failures[0]?.message).toContain(said);
      expect(() => engineAnswers(questionsOf('partial'), { ...environment, ...REQUIRED })).toThrow(
        `it answered ${String(count)} of 4 questions`,
      );
    },
  );

  it('throws when the engine is required', () => {
    expect(() => engineAnswers(questionsOf('required'), engineAt(MISSING, REQUIRED))).toThrow(
      'NITPICKER_SOLVER_ENGINE=required, but it cannot run',
    );
    expect(() =>
      engineAnswers(questionsOf('required'), engineAt(stubEngine([], 2), REQUIRED)),
    ).toThrow('logic-decide ended with 2');
  });
});
