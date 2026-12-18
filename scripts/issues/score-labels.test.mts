import { describe, expect, it } from 'vitest';
import { parseArguments, plan, run, type Api, type Issue } from './score-labels.mts';
import { rank } from './share.mts';

const high = ['impact: high', 'confidence: measured', 'size: XS'];
const small = ['impact: small', 'confidence: measured', 'size: XS'];

describe('rank', () => {
  it('gives each open blocker an even part of the share of what it blocks', () => {
    const ranked = rank(
      [
        { number: 1, labels: high, blockedBy: [2, 3, 99] },
        { number: 2, labels: small, blockedBy: [] },
        { number: 3, labels: small, blockedBy: [] },
      ],
      0.3,
    );
    expect(ranked.get(1)?.score).toBeCloseTo(1 / 2.585, 3);
    expect(ranked.get(2)?.boost).toBeCloseTo(0.15);
    expect(ranked.get(2)?.score).toBeCloseTo(0.25);
  });

  it('passes the share down a chain and survives a cycle', () => {
    const chain = rank(
      [
        { number: 1, labels: high, blockedBy: [2] },
        { number: 2, labels: small, blockedBy: [3] },
        { number: 3, labels: small, blockedBy: [] },
      ],
      0.5,
    );
    expect(chain.get(2)?.boost).toBeCloseTo(0.5);
    expect(chain.get(3)?.boost).toBeCloseTo(0.3);
    const cycle = rank(
      [
        { number: 1, labels: small, blockedBy: [2] },
        { number: 2, labels: small, blockedBy: [1] },
      ],
      0.5,
    );
    expect(cycle.get(1)?.score).toBeGreaterThan(0);
  });

  it('gives the same result whatever the order, and ignores a self-block', () => {
    const nodes = [
      { number: 1, labels: high, blockedBy: [2, 1] },
      { number: 2, labels: small, blockedBy: [3] },
      { number: 3, labels: high, blockedBy: [1] },
    ];
    const forward = rank(nodes);
    const backward = rank([...nodes].reverse());
    for (const node of nodes)
      expect(backward.get(node.number)?.score).toBeCloseTo(
        forward.get(node.number)?.score ?? -1,
        9,
      );
    expect(forward.get(1)?.score).toBeGreaterThan(0.5);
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

const labelled = (
  number: number,
  names: readonly string[],
  blockedBy = 0,
  state = 'open',
): Issue => ({
  number,
  state,
  labels: names.map((name) => ({ name })),
  repository_url: 'https://api.github.com/repos/Owner/Repo',
  issue_dependencies_summary: { blocked_by: blockedBy },
});

function fakeApi(responses: Readonly<Record<string, unknown>>) {
  const calls: string[] = [];
  const api: Api = {
    get: <T,>(path: string) => {
      if (!(path in responses)) throw new Error(`unexpected ${path}`);
      return responses[path] as T;
    },
    addLabels: (issue, labels) => calls.push(`add #${issue} ${labels.join('|')}`),
    removeLabel: (issue, label) => calls.push(`remove #${issue} ${label}`),
  };
  return { api, calls };
}

const repository = 'owner/repo';
const list = `repos/${repository}/issues?state=open&per_page=100&page=1`;

describe('run', () => {
  it('sweeps open issues, skips pull requests, and only writes with apply', () => {
    const { api, calls } = fakeApi({
      [list]: [
        labelled(1, [...high, 'score: 0.1+']),
        labelled(2, [...high, 'score: 0.4+']),
        {
          ...labelled(3, high),
          pull_request: {},
        },
      ],
    });
    const lines: string[] = [];
    run(api, { repository, apply: false }, (line) => lines.push(line));
    expect(calls).toEqual([]);
    expect(lines.at(-1)).toBe('2 issues checked, 1 to relabel');
    run(api, { repository, apply: true }, () => {});
    expect(calls).toEqual(['add #1 score: 0.4+', 'remove #1 score: 0.1+']);
  });

  it('reads blocked-by links and ignores closed and foreign blockers', () => {
    const { api } = fakeApi({
      [list]: [labelled(1, high, 1), labelled(2, small)],
      [`repos/${repository}/issues/1/dependencies/blocked_by?per_page=100&page=1`]: [
        labelled(2, small),
        labelled(5, small, 0, 'closed'),
        { ...labelled(2, small), repository_url: 'https://api.github.com/repos/other/repo' },
      ],
    });
    const lines: string[] = [];
    const planned = run(api, { repository, apply: false }, (line) => lines.push(line));
    expect(planned.find((change) => change.number === 2)?.boost).toBeCloseTo(0.5);
    expect(lines).toContain('#2  0.6000  (0.5000 from blocked issues)  add score: 0.4+');
  });

  it('pages through more than 100 issues and names missing labels', () => {
    const first = Array.from({ length: 100 }, (_, index) =>
      labelled(index + 10, [...high, 'score: 0.4+']),
    );
    const { api } = fakeApi({
      [list]: first,
      [`repos/${repository}/issues?state=open&per_page=100&page=2`]: [
        labelled(200, ['impact: high', 'size: S']),
      ],
    });
    const lines: string[] = [];
    expect(run(api, { repository, apply: false }, (line) => lines.push(line))).toHaveLength(101);
    expect(lines).toContain('#200  unscored  missing confidence');
  });
});

describe('plan', () => {
  it('reports repeated labels', () => {
    expect(
      plan([{ number: 9, labels: [...high, 'size: M'], blockedBy: [] }])[0]?.conflicts,
    ).toEqual(['size']);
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
