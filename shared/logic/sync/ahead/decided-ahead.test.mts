import { describe, expect, it } from 'vitest';
import { decide } from '../../decide.mts';
import { countQuestions } from '../../test-support/build.mts';
import type { Term } from '../../typed/term-types.mts';
import { required } from '../../typed/term-parts.mts';
import type { Finding } from '../../../values/findings.mts';
import { solverBudget } from '../budget.mts';
import { decideSync, noteQuestions, settledAhead } from '../decide-sync.mts';
import { decideAll } from './decide-pool.mts';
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

function expectedOf(asked: [Term[], Term][]): Promise<string[]> {
  return Promise.all(asked.map(([conditions, query]) => decide(conditions, query)));
}

describe('decideAll', () => {
  it('answers a batch in the order asked, like decide', async () => {
    const asked = countQuestions('batch');
    const requests = asked.map(([conditions, query]) => ({
      explain: false,
      conditions,
      query,
      options: {},
    }));

    expect(decideAll(requests, { workers: 3 })).toEqual(await expectedOf(asked));
  });
});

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

  it('gives the run the answers the solver gives, found on several threads', async () => {
    const asked = countQuestions('ahead');
    const run = () => asked.map(([conditions, query]) => decideSync(conditions, query));

    expect(decidedAhead(run, { decisionWorkers: 3 })).toEqual(await expectedOf(asked));
  });

  it('still counts each answer found ahead against the budget of the run', () => {
    const asked = countQuestions('budget');
    const run = () => {
      const budget = solverBudget(2);
      return asked.map(([conditions, query]) => decideSync(conditions, query, { budget }));
    };

    expect(decidedAhead(run, { decisionWorkers: 2 }).slice(2)).toEqual(['open', 'open']);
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
      decidedAhead(run, { decisionWorkers: 2 }).map((findings) => identitiesOf(findings)),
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

  it('asks Z3 only what answerFirst leaves out', async () => {
    const asked = countQuestions('first');
    const expected = await expectedOf(asked);
    const run = () => asked.map(([conditions, query]) => decideSync(conditions, query));
    const handed: number[] = [];
    const answerFirst = (noted: readonly [string, unknown][]): [string, unknown][] => {
      handed.push(noted.length);
      return noted.slice(0, 1).map(([id]): [string, unknown] => [id, 'unreachable']);
    };

    expect([decidedAhead(run, { decisionWorkers: 2, answerFirst }), handed]).toEqual([
      ['unreachable', ...expected.slice(1)],
      [asked.length],
    ]);
  });

  it('hands answerFirst the questions its own answers lead to, and repeats only what they change', () => {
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

    const findings = decidedAhead(run, {
      answerFirst(questions) {
        const round = required(answers[handed.length], 'round');
        handed.push(questions.length);
        return round.map((answer, index): [string, unknown] => [
          required(questions[index], 'question')[0],
          answer,
        ]);
      },
    });

    expect([identitiesOf(findings), handed, runs]).toEqual([
      ['unreachable', 'open'],
      [2, 1],
      ['settled', 'stuck', 'settled', 'settled', 'settled', 'stuck'],
    ]);
  });

  it('runs once, as asked, with one solver thread', () => {
    const runs: string[] = [];

    decidedAhead(() => runs.push('run'), { decisionWorkers: 1 });

    expect(runs).toEqual(['run']);
  });
});
