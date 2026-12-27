import { describe, expect, it } from 'vitest';
import { run, type Api } from '../score-sweep.mts';
import {
  FAILURES_TO_STOP,
  fieldChanges,
  SCORE_FIELD_ID,
  scoreRequest,
  storedScore,
  WRITES_PER_RUN,
  writeScores,
} from './score-field.mts';

const entry = (value: unknown, id = SCORE_FIELD_ID) => ({ issue_field_id: id, value });

describe('storedScore', () => {
  it('reads the Score value and ignores other fields and bad input', () => {
    expect(storedScore([null, entry(3, 1), entry('0.25')])).toBeCloseTo(0.25);
    expect(storedScore([entry(3, 1)])).toBeUndefined();
    expect(storedScore(undefined)).toBeUndefined();
  });
});

describe('fieldChanges', () => {
  it('writes only what differs, highest old or new first, and clears a lost score', () => {
    const stored = new Map([
      [1, 0.333333],
      [2, 0.5],
      [3, 0.9],
    ]);
    const issues = [
      { number: 1, score: 1 / 3 },
      { number: 3, score: undefined },
      { number: 4, score: 0.2 },
      { number: 2, score: 2 / 3 },
      { number: 5, score: undefined },
    ];
    const changes = fieldChanges(issues, stored);
    expect(changes.map((change) => change.number)).toEqual([3, 2, 4]);
    expect(changes[0]?.value).toBeUndefined();
    expect(changes[1]?.value).toBeCloseTo(0.666667, 9);
    expect(changes[2]?.value).toBeCloseTo(0.2, 9);
  });
});

describe('scoreRequest', () => {
  const path = 'repos/owner/repo/issues/4/issue-field-values';

  it('posts a value and deletes a lost one', () => {
    expect(scoreRequest('owner/repo', { number: 4, value: 0.25 })).toEqual({
      args: ['-X', 'POST', path, '--input', '-'],
      input: `{"issue_field_values":[{"field_id":${String(SCORE_FIELD_ID)},"value":0.25}]}`,
    });
    expect(scoreRequest('owner/repo', { number: 4, value: undefined })).toEqual({
      args: ['-X', 'DELETE', `${path}/${String(SCORE_FIELD_ID)}`],
    });
  });
});

describe('writeScores', () => {
  const changes = Array.from({ length: WRITES_PER_RUN + 5 }, (_, index) => ({
    number: index + 1,
    value: 1,
  }));

  it('caps the writes of one run', () => {
    expect(writeScores(changes, () => undefined)).toBe(WRITES_PER_RUN);
  });

  it('goes on past one failed write, then fails the run', () => {
    const tried: number[] = [];
    const write = ({ number }: { number: number }) => {
      tried.push(number);
      if (number === 2) {
        throw new Error('rejected');
      }
    };
    expect(() => writeScores(changes, write)).toThrow(
      `1 score writes failed, ${String(WRITES_PER_RUN - 1)} succeeded`,
    );
    expect(tried).toHaveLength(WRITES_PER_RUN);
  });

  it('stops after several failures in a row', () => {
    let tries = 0;
    const write = () => {
      tries += 1;
      throw new Error('rate limited');
    };
    expect(() => writeScores(changes, write)).toThrow('rate limited');
    expect(tries).toBe(FAILURES_TO_STOP);
  });
});

describe('run with exact scores', () => {
  const issue = (number: number, values: unknown[] = []) => ({
    number,
    state: 'open',
    labels: ['impact: high', 'confidence: measured', 'size: XS'].map((name) => ({
      name,
    })),
    issue_field_values: values,
  });
  const sweep = (apply: boolean) => {
    const written: number[] = [];
    const lines: string[] = [];
    const api: Api = {
      get: () => [issue(1, [entry(1)]), issue(2)],
      writeScore: ({ number }) => written.push(number),
    };
    run(api, { repository: 'owner/repo', apply }, (line) => lines.push(line));
    return { written, last: lines.at(-1) };
  };

  it('writes the exact score only with apply', () => {
    expect(sweep(false)).toEqual({
      written: [],
      last: '2 issues checked, 1 scores out of date, 0 written',
    });
    expect(sweep(true)).toEqual({
      written: [2],
      last: '2 issues checked, 1 scores out of date, 1 written',
    });
  });
});
