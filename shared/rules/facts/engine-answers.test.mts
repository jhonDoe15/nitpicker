import { describe, expect, it } from 'vitest';
import { findEngine } from '../../engine/engine-binary.mts';
import { decide } from '../../logic/decide.mts';
import { decidedAhead } from '../../logic/sync/ahead/decided-ahead.mts';
import { decideSync } from '../../logic/sync/decide-sync.mts';
import { binary, name, not, number } from '../../logic/test-support/build.mts';
import type { DecisionQuestion } from '../../logic/typed/solver-types.mts';
import type { Term } from '../../logic/typed/term-types.mts';
import { solverAnswers } from './engine-answers.mts';

function questions(label: string): [Term[], Term][] {
  const count = name(`${label}Count`);
  return [
    [[not(binary('>', count, number('10')))], binary('>', count, number('20'))],
    [[binary('>', count, number('20'))], binary('>', count, number('10'))],
    [[binary('>', count, number('10'))], binary('>', count, number('20'))],
    [[binary('<', count, number('0'))], binary('>', count, number('5'))],
  ];
}

function requestsOf(label: string): [string, DecisionQuestion][] {
  return questions(label).map(([conditions, query], index): [string, DecisionQuestion] => [
    `question ${String(index)}`,
    { explain: false, conditions, query, options: {} },
  ]);
}

const withEngine = findEngine(process.env) !== undefined;

describe('solverAnswers', () => {
  it.skipIf(!withEngine)(
    'answers what the engine settles, like decide, and leaves the open ones out',
    async () => {
      const expected = await Promise.all(
        questions('engine').map(([conditions, query]) => decide(conditions, query)),
      );
      const requests = requestsOf('engine');
      const answer = solverAnswers({ ...process.env, NITPICKER_SOLVER_ENGINE: 'on' });

      expect(answer?.(requests)).toEqual(
        requests
          .map(([id], index): [string, unknown] => [id, expected[index]])
          .filter(([, result]) => result !== 'open'),
      );
    },
  );

  it('is not there when the engine is switched off', () => {
    expect(solverAnswers({ NITPICKER_SOLVER_ENGINE: 'off' })).toBeUndefined();
  });

  it.skipIf(!withEngine)('finds the same things with the engine on and off', () => {
    const asked = questions('same');
    const run = () => asked.map(([conditions, query]) => decideSync(conditions, query));
    const answerFirst = solverAnswers(process.env);
    const first = answerFirst === undefined ? {} : { answerFirst };

    expect(decidedAhead(run, { decisionWorkers: 2, ...first })).toEqual(
      decidedAhead(run, { decisionWorkers: 2 }),
    );
  });

  it('fails when the engine is required and cannot run', () => {
    const environment = {
      NITPICKER_SOLVER_ENGINE: 'required',
      NITPICKER_ENGINE: '/nonexistent/nitpicker-engine',
    };

    expect(() => solverAnswers(environment)).toThrow('NITPICKER_SOLVER_ENGINE=required, but');
  });
});
