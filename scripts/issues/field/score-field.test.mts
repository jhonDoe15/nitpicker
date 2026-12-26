import { describe, expect, it } from 'vitest';
import { run, type Api } from '../score-labels.mts';
import { fieldChanges, storedScore, WRITES_PER_RUN } from './score-field.mts';

const entry = (value: unknown, name = 'Score') => ({
  issue_field_id: 7,
  issue_field_name: name,
  value,
});

describe('storedScore', () => {
  it('reads the Score value and ignores other fields and bad input', () => {
    expect(storedScore([null, entry(3, 'Effort'), entry('0.25')])).toEqual({
      fieldId: 7,
      value: 0.25,
    });
    expect(storedScore([{ issue_field_name: 'Score', value: 1 }])).toBeUndefined();
    expect(storedScore(undefined)).toBeUndefined();
  });
});

describe('fieldChanges', () => {
  it('writes only what differs, highest first, and clears a lost score', () => {
    const stored = new Map([
      [1, { fieldId: 7, value: 0.333333 }],
      [2, { fieldId: 7, value: 0.5 }],
      [3, { fieldId: 7, value: 0.1 }],
    ]);
    const issues = [
      { number: 1, score: 1 / 3 },
      { number: 3, score: undefined },
      { number: 4, score: 0.2 },
      { number: 2, score: 2 / 3 },
      { number: 5, score: undefined },
    ];
    expect(fieldChanges(issues, stored)).toEqual([
      { number: 2, fieldId: 7, value: 0.666667 },
      { number: 4, fieldId: 7, value: 0.2 },
      { number: 3, fieldId: 7, value: undefined },
    ]);
  });

  it('cannot tell the field id when no issue carries the field', () => {
    expect(fieldChanges([{ number: 1, score: 1 }], new Map())).toBeUndefined();
  });
});

describe('run with a Score field', () => {
  const issue = (number: number, values: unknown[] = []) => ({
    number,
    state: 'open',
    labels: ['impact: high', 'confidence: measured', 'size: XS', 'score: 0.4+'].map((name) => ({
      name,
    })),
    issue_field_values: values,
  });
  const sweep = (issues: readonly unknown[], apply: boolean) => {
    const written: number[] = [];
    const lines: string[] = [];
    const api: Api = {
      get: (path) => {
        const page = Number(path.slice(path.lastIndexOf('=') + 1));
        return issues.slice((page - 1) * 100, page * 100);
      },
      addLabels: () => undefined,
      removeLabel: () => undefined,
      writeScore: ({ number }) => written.push(number),
    };
    run(api, { repository: 'owner/repo', apply }, (line) => lines.push(line));
    return { written, last: lines.at(-1) };
  };

  it('writes the exact score only with apply', () => {
    const issues = [issue(1, [entry(1)]), issue(2)];
    expect(sweep(issues, false)).toEqual({
      written: [],
      last: '1 exact scores out of date, 0 written',
    });
    expect(sweep(issues, true)).toEqual({
      written: [2],
      last: '1 exact scores out of date, 1 written',
    });
  });

  it('caps the writes of one run', () => {
    const extra = 5;
    const issues = Array.from({ length: WRITES_PER_RUN + extra }, (_, index) =>
      issue(index + 1, index === 0 ? [entry(9)] : []),
    );
    const result = sweep(issues, true);
    expect(result.written).toHaveLength(WRITES_PER_RUN);
    expect(result.last).toBe(
      `${String(issues.length)} exact scores out of date, ${String(WRITES_PER_RUN)} written`,
    );
  });
});
