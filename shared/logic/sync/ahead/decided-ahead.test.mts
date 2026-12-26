import { describe, expect, it } from 'vitest';
import { countQuestions } from '../../test-support/build.mts';
import type { DecisionQuestion } from '../../typed/solver-types.mts';
import { required } from '../../typed/term-parts.mts';
import type { Finding } from '../../../values/findings.mts';
import { solverBudget } from '../budget.mts';
import { decideSync, noteQuestions, settledAhead } from '../decide-sync.mts';
import { decidedAhead } from './decided-ahead.mts';

function found(identity: string): Finding {
  return {
    tool: 'test',
    rule: 'test',
    path: 'test',
    identity,
    message: '',
    classification: 'test',
  };
}

function identitiesOf(findings: readonly Finding[]): string[] {
  return findings.map(({ identity }) => identity);
}

const COUNT_ANSWERS = ['false', 'true', 'open', 'false'];

describe('decidedAhead', () => {
  it('notes the questions of a dry run as open without asking the solver', () => {
    const [conditions, query] = required(countQuestions('noted')[0], 'question');
    const answers: string[] = [];

    const noted = noteQuestions(() => answers.push(decideSync(conditions, query)), {
      keepSettled: false,
    });

    expect(answers).toEqual(['open']);
    expect(noted).toHaveLength(1);
  });

  it('gives the run the answers the engine gives', () => {
    const asked = countQuestions('ahead');
    const run = () => asked.map(([conditions, query]) => decideSync(conditions, query));

    expect(decidedAhead(run)).toEqual(COUNT_ANSWERS);
  });

  it('asks the questions of a run inside another in the batch of the outer one', () => {
    const asked = countQuestions('nested');
    const batches: number[] = [];
    const run = () => asked.map(([conditions, query]) => decideSync(conditions, query));
    const never = (): never => {
      throw new Error('the inner run asked the solver');
    };

    const answers = decidedAhead(
      () => decidedAhead(run, never),
      (questions) => {
        batches.push(questions.length);
        return ['open', 'open', 'open', 'open'];
      },
    );

    expect([answers, batches]).toEqual([['open', 'open', 'open', 'open'], [4]]);
  });

  it('still counts each answer found ahead against the budget of the run', () => {
    const asked = countQuestions('budget');
    const run = () => {
      const budget = solverBudget(2);
      return asked.map(([conditions, query]) => decideSync(conditions, query, { budget }));
    };

    expect(decidedAhead(run).slice(2)).toEqual(['open', 'open']);
  });

  it('does not repeat a part of the run that asked the solver nothing in the dry run', () => {
    const [conditions, query] = required(countQuestions('settled')[0], 'question');
    const parts = { quiet: {}, asking: {} };
    const runs: string[] = [];
    function run(): Finding[][] {
      const quiet = settledAhead(parts.quiet, () => {
        runs.push('quiet');
        return [found('quiet')];
      });
      const asking = settledAhead(parts.asking, () => {
        runs.push('asking');
        return [found(decideSync(conditions, query))];
      });
      return [quiet, asking];
    }

    expect([
      decidedAhead(run).map((findings) => identitiesOf(findings)),
      runs,
      identitiesOf(
        settledAhead(parts.quiet, () => [found('run again after the answers are forgotten')]),
      ),
    ]).toEqual([
      [['quiet'], ['false']],
      ['quiet', 'asking', 'asking', 'asking'],
      ['run again after the answers are forgotten'],
    ]);
  });

  it('keeps no result of a dry run that was not asked to', () => {
    const part = {};
    const runs: string[] = [];

    noteQuestions(
      () =>
        settledAhead(part, () => {
          runs.push('dry');
          return [];
        }),
      { keepSettled: false },
    );
    settledAhead(part, () => {
      runs.push('real');
      return [];
    });

    expect(runs).toEqual(['dry', 'real']);
  });

  it('asks nothing again when the solver did not run', () => {
    const run = () =>
      countQuestions('silent').map(([conditions, query]) => decideSync(conditions, query));
    const handed: number[] = [];
    const answerNothing = (questions: readonly DecisionQuestion[]) => {
      handed.push(questions.length);
      return [];
    };

    expect([decidedAhead(run, answerNothing), handed]).toEqual([
      ['open', 'open', 'open', 'open'],
      [4],
    ]);
  });

  it('hands on the questions its answers lead to, and repeats only what they change', () => {
    const [followUp, opening, stuck] = countQuestions('rounds').map(
      ([conditions, query]) =>
        () =>
          decideSync(conditions, query),
    );
    const parts = { settled: {}, stuck: {} };
    const runs: string[] = [];
    function run(): Finding[] {
      const settled = settledAhead(parts.settled, () => {
        runs.push('settled');
        return opening?.() === 'true' ? [found(String(followUp?.()))] : [];
      });
      const open = settledAhead(parts.stuck, () => {
        runs.push('stuck');
        return [found(String(stuck?.()))];
      });
      return [...settled, ...open];
    }
    const handed: number[] = [];
    const answers = [['true'], ['unreachable']];

    const findings = decidedAhead(run, (questions) => {
      const round = required(answers[handed.length], 'round');
      handed.push(questions.length);
      return round;
    });

    expect([identitiesOf(findings), handed, runs]).toEqual([
      ['unreachable', 'open'],
      [2, 1],
      ['settled', 'stuck', 'settled', 'settled', 'settled', 'stuck'],
    ]);
  });
});
