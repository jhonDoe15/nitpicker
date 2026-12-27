import { describe, expect, it } from 'vitest';
import { parseArguments, plan, run, toIssue, type Api } from './score-sweep.mts';
import { SCORE_FIELD_ID } from './field/score-field.mts';
import { BLOCKER_SHARE, rank } from './share.mts';

const high = ['impact: high', 'confidence: measured', 'size: XS'];
const small = ['impact: small', 'confidence: measured', 'size: XS'];
const SMALL_SCORE = 0.1;
const HALVED = 1 / 2;
const FULL_PAGE = 10 ** 2;

describe('rank', () => {
  it('gives each open blocker an even part of the share of what it blocks', () => {
    const ranked = rank([
      { number: 1, labels: high, blockedBy: [2, 3, 99] },
      { number: 2, labels: small, blockedBy: [] },
      { number: 3, labels: small, blockedBy: [] },
    ]);
    expect(ranked.get(1)?.score).toBeCloseTo(1 / (1 + Math.log2(3)));
    expect(ranked.get(2)?.boost).toBeCloseTo(BLOCKER_SHARE / 2);
    expect(ranked.get(2)?.score).toBeCloseTo(SMALL_SCORE + BLOCKER_SHARE / 2);
  });

  it('passes the share down a chain', () => {
    const chain = rank([
      { number: 1, labels: high, blockedBy: [2] },
      { number: 2, labels: small, blockedBy: [3] },
      { number: 3, labels: small, blockedBy: [] },
    ]);
    expect(chain.get(2)?.boost).toBeCloseTo(BLOCKER_SHARE);
    expect(chain.get(3)?.boost).toBeCloseTo(BLOCKER_SHARE * (SMALL_SCORE + BLOCKER_SHARE));
  });

  it('gives the same result whatever the order, and ignores a self-block', () => {
    const nodes = [
      { number: 1, labels: high, blockedBy: [2, 1] },
      { number: 2, labels: small, blockedBy: [3] },
      { number: 3, labels: high, blockedBy: [1] },
    ];
    const scores = (ranked: ReturnType<typeof rank>) =>
      [1, 2, 3].map((n) => ranked.get(n)?.score?.toFixed(9));
    expect(scores(rank([...nodes].reverse()))).toEqual(scores(rank(nodes)));
    expect(rank(nodes).get(1)?.score).toBeGreaterThan(BLOCKER_SHARE);
  });

  it('gives no share from an issue that has no score', () => {
    const ranked = rank([
      { number: 1, labels: ['impact: high'], blockedBy: [2] },
      { number: 2, labels: small, blockedBy: [] },
    ]);
    expect(ranked.get(1)?.score).toBeUndefined();
    expect(ranked.get(2)?.boost).toBe(0);
  });
});

const labelled = (number: number, names: readonly string[], blockedBy = 0, state = 'open') => ({
  number,
  state,
  labels: names.map((name) => ({ name })),
  repository_url: 'https://api.github.com/repos/Owner/Repo',
  issue_dependencies_summary: { blocked_by: blockedBy },
});

function fakeApi(responses: ReadonlyMap<string, unknown>) {
  const calls: string[] = [];
  const api: Api = {
    get: (path) => {
      if (!responses.has(path)) {
        throw new Error(`unexpected ${path}`);
      }
      return responses.get(path);
    },
    writeScore: ({ number, value }) => calls.push(`score #${String(number)} ${String(value)}`),
  };
  return { api, calls };
}

const repository = 'owner/repo';
const list = `repos/${repository}/issues?state=open&per_page=100&page=1`;
const holding = (issue: object, value: number) => ({
  ...issue,
  issue_field_values: [{ issue_field_id: SCORE_FIELD_ID, value }],
});

describe('run', () => {
  it('sweeps open issues, skips pull requests, and only writes with apply', () => {
    const { api, calls } = fakeApi(
      new Map<string, unknown>([
        [
          list,
          [
            holding(labelled(1, high), 0.1),
            holding(labelled(2, high), 1),
            { ...labelled(3, high), pull_request: {} },
          ],
        ],
      ]),
    );
    const lines: string[] = [];
    run(api, { repository, apply: false }, (line) => lines.push(line));
    expect(calls).toEqual([]);
    expect(lines).toEqual(['#1  1.000000', '2 issues checked, 1 scores out of date, 0 written']);
    run(api, { repository, apply: true }, () => undefined);
    expect(calls).toEqual(['score #1 1']);
  });

  it('reads blocked-by links and ignores closed and foreign blockers', () => {
    const { api } = fakeApi(
      new Map<string, unknown>([
        [list, [holding(labelled(1, high, 1), HALVED), labelled(2, small)]],
        [
          `repos/${repository}/issues/1/dependencies/blocked_by?per_page=100&page=1`,
          [
            labelled(2, small),
            labelled(5, small, 0, 'closed'),
            { ...labelled(2, small), repository_url: 'https://api.github.com/repos/other/repo' },
          ],
        ],
      ]),
    );
    const lines: string[] = [];
    run(api, { repository, apply: false }, (line) => lines.push(line));
    expect(lines).toEqual([
      '#2  0.600000  (0.5000 from blocked issues)',
      '2 issues checked, 1 scores out of date, 0 written',
    ]);
  });

  it('pages through more than 100 issues and names missing labels', () => {
    const first = Array.from({ length: FULL_PAGE }, (_, index) =>
      holding(labelled(index + 10, high), 1),
    );
    const { api } = fakeApi(
      new Map<string, unknown>([
        [list, first],
        [
          `repos/${repository}/issues?state=open&per_page=100&page=2`,
          [labelled(200, ['impact: high', 'size: S'])],
        ],
      ]),
    );
    const lines: string[] = [];
    expect(run(api, { repository, apply: false }, (line) => lines.push(line))).toHaveLength(101);
    expect(lines).toEqual([
      '#200  unscored  missing confidence',
      '101 issues checked, 0 scores out of date, 0 written',
    ]);
  });
});

describe('run on odd input', () => {
  it('skips bad pages and items, clears a score it cannot compute, and names repeated labels', () => {
    const { api, calls } = fakeApi(
      new Map<string, unknown>([
        [
          list,
          [null, holding(labelled(4, ['impact: high']), 0.2), labelled(5, [...high, 'size: M'])],
        ],
      ]),
    );
    const lines: string[] = [];
    run(api, { repository, apply: true }, (line) => lines.push(line));
    expect(lines).toEqual([
      '#4  unscored  missing confidence, size',
      '#5  1.000000  several size labels',
      '2 issues checked, 2 scores out of date, 2 written',
    ]);
    expect(calls).toEqual(['score #5 1', 'score #4 undefined']);
  });

  it('reads a blocked-by page that is not a list as no blockers', () => {
    const { api } = fakeApi(
      new Map<string, unknown>([
        [list, [holding(labelled(6, high, 1), 1)]],
        [`repos/${repository}/issues/6/dependencies/blocked_by?per_page=100&page=1`, {}],
      ]),
    );
    const lines: string[] = [];
    run(api, { repository, apply: false }, (line) => lines.push(line));
    expect(lines).toEqual(['1 issues checked, 0 scores out of date, 0 written']);
  });
});

describe('toIssue', () => {
  it('reads an issue without labels', () => {
    expect(toIssue({ number: 8, state: 'closed' })?.labels).toEqual([]);
  });

  it('rejects values without a number and state, and fills defaults', () => {
    expect(toIssue({ number: 'x' })).toBeUndefined();
    expect(toIssue(null)).toBeUndefined();
    expect(toIssue({ number: 4, state: 'open', labels: [{ name: 7 }] })).toEqual({
      number: 4,
      state: 'open',
      pullRequest: false,
      labels: [],
      repositoryUrl: '',
      blockedBy: 0,
    });
  });
});

describe('plan', () => {
  it('reports repeated labels', () => {
    expect(
      plan([{ number: 9, labels: [...high, 'size: M'], blockedBy: [] }]).map(
        (change) => change.conflicts,
      ),
    ).toEqual([['size']]);
  });
});

describe('parseArguments', () => {
  it('reads the apply flag and the repository', () => {
    expect(parseArguments(['--apply'], { GITHUB_REPOSITORY: 'a/b' })).toEqual({
      repository: 'a/b',
      apply: true,
    });
    expect(parseArguments([], {})).toEqual({ repository: 'jhonDoe15/nitpicker', apply: false });
  });
});
