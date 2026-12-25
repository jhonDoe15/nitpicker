import { readFileSync, writeSync } from 'node:fs';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const responses = new Map<string, unknown>();
const calls: string[] = [];
const failing = new Map<string, string>();
const bodies: unknown[] = [];

function keyOf(args: readonly string[]): string {
  const route = args.at(-1) ?? '';
  const methodIndex = args.indexOf('-X');
  const method = methodIndex === -1 ? 'GET' : (args[methodIndex + 1] ?? 'GET');
  const page = args.find((arg) => arg.startsWith('page='));
  return [method, route, page].filter((part) => part !== undefined).join(' ');
}

const history = vi.hoisted(() => ({
  main: new Set<string>(),
  merges: new Map<string, string[]>(),
}));

vi.mock('node:child_process', () => ({
  execFileSync: (
    _command: string,
    args: readonly string[],
    options: { stdio: [unknown, number, unknown] },
  ) => {
    const key = keyOf(args);
    calls.push(key);
    const failure = failing.get(key);
    if (failure !== undefined) {
      throw new Error(failure);
    }
    const input = args.indexOf('--input');
    if (input !== -1) {
      bodies.push(JSON.parse(readFileSync(args[input + 1] ?? '', 'utf8')));
    }
    const body = responses.get(key);
    if (body !== undefined) {
      writeSync(options.stdio[1], JSON.stringify(body));
    }
    return Buffer.from('');
  },
}));

const { main } = await import('./fixed-on-integration.mts');
const { LABEL: label, fixedComment: comment } = await import('./issue-text.mts');
const github = await import('./github.mts');

const repository = 'owner/repo';
const base = `repos/${repository}`;
const page = (route: string) => `GET ${route}${route.includes('?') ? '&' : '?'}per_page=100&page=1`;

let output: string[];
let errors: string[];
const streams = {
  pause: () => undefined,
  history: () => ({
    onMain: (found: { mergeCommit: string }) => history.main.has(found.mergeCommit),
    messagesOfMerge: (commit: string) => history.merges.get(commit),
  }),
  out: { write: (text: string) => output.push(text) },
  err: { write: (text: string) => errors.push(text) },
};

beforeEach(() => {
  responses.clear();
  calls.length = 0;
  failing.clear();
  bodies.length = 0;
  history.main.clear();
  history.merges.clear();
  output = [];
  errors = [];
  process.exitCode = undefined;
});

afterEach(() => {
  vi.restoreAllMocks();
  process.exitCode = undefined;
});

const merged = page(`${base}/pulls?state=closed&base=integration&sort=updated&direction=desc`);
const open = page(`${base}/issues?state=open&sort=created&direction=asc`);
const comments = (window = '') =>
  page(`${base}/issues/comments?sort=updated&direction=asc${window}`);

function commentsOn(...entries: (readonly [number, string])[]): object[] {
  return entries.map(([issue, body], id) => ({
    id,
    issue_url: `https://api.github.com/${base}/issues/${String(issue)}`,
    body,
  }));
}

function pullRequest(number: number, body: string, commit: string, mergedAt: string | null) {
  return {
    number,
    title: 'Fix things',
    body,
    merged_at: mergedAt,
    merge_commit_sha: commit,
    updated_at: '2026-12-16',
  };
}

function mergedPullRequests(): void {
  responses.set('GET search/issues page=1', { items: [{ created_at: '2026-12-10T00:00:00Z' }] });
  responses.set(merged, [
    pullRequest(30, 'Fixes #1, #2 and #3', 'abc', '2026-12-15T00:00:00Z'),
    pullRequest(31, 'Fixes #9', 'def', '2026-12-15T00:00:00Z'),
    pullRequest(32, 'Fixes #8', 'ghi', null),
    pullRequest(33, 'Also fixes #4', 'squashed', '2026-12-15T00:00:00Z'),
  ]);
  history.main.add('def');
  history.merges.set('abc', ['Fix the last one (#4)\n\nFixes #4']);
  responses.set(page(`${base}/pulls/33/commits`), [{ commit: { message: 'Fixes #5' } }]);
}

describe('label mode', () => {
  it('labels and comments the open issues a pending pull request fixes, once', () => {
    mergedPullRequests();
    responses.set(open, [
      { number: 1, labels: [] },
      { number: 2, labels: [{ name: label }] },
      { number: 4, labels: [{ name: label }] },
      { number: 5, labels: [{ name: label }] },
      { number: 8, labels: [] },
      { number: 9, labels: [], pull_request: {} },
    ]);
    responses.set(
      comments('&since=2026-12-07T00:00:00Z'),
      commentsOn([2, 'unrelated'], [4, comment(30)]),
    );
    main(['label', '--apply'], { GITHUB_REPOSITORY: repository }, streams);
    expect(output).toEqual([
      '#1: fixed by #30\n',
      '#2: fixed by #30\n',
      '#4: fixed by #33\n',
      '#5: fixed by #33\n',
    ]);
    expect(calls.filter((call) => call.startsWith('POST'))).toEqual([
      `POST ${base}/issues/1/labels`,
      `POST ${base}/issues/1/comments`,
      `POST ${base}/issues/2/comments`,
      `POST ${base}/issues/4/comments`,
      `POST ${base}/issues/5/comments`,
    ]);
  });

  it('labels once and comments once per pull request on an issue several of them fix', () => {
    mergedPullRequests();
    responses.set(merged, [
      pullRequest(30, 'Fixes #1 and #2', 'abc', '2026-12-15'),
      pullRequest(34, 'Fixes #1', 'jkl', '2026-12-15'),
    ]);
    history.merges.set('jkl', []);
    responses.set(open, [
      { number: 1, labels: [] },
      { number: 2, labels: [] },
    ]);
    responses.set(comments('&since=2026-12-07T00:00:00Z'), commentsOn([2, comment(30)]));
    main(['label', '--apply'], { GITHUB_REPOSITORY: repository }, streams);
    expect(calls.filter((call) => call.startsWith('POST'))).toEqual([
      `POST ${base}/issues/1/labels`,
      `POST ${base}/issues/1/comments`,
      `POST ${base}/issues/2/labels`,
      `POST ${base}/issues/1/comments`,
    ]);
  });

  it('reads lists only, so the calls do not grow with each pull request or issue', () => {
    mergedPullRequests();
    responses.set(open, [{ number: 1, labels: [] }]);
    main(['label'], { GITHUB_REPOSITORY: repository }, streams);
    expect(output).toEqual(['#1: fixed by #30 (dry run)\n']);
    expect(calls).toEqual([
      'GET search/issues page=1',
      merged,
      page(`${base}/pulls/33/commits`),
      open,
      comments('&since=2026-12-07T00:00:00Z'),
    ]);
  });
});

describe('write limits', () => {
  it('leaves what a rate limit refused to a later run, without failing this one', () => {
    mergedPullRequests();
    responses.set(open, [
      { number: 1, labels: [] },
      { number: 2, labels: [] },
    ]);
    failing.set(`POST ${base}/issues/1/comments`, 'secondary rate limit');
    main(['label', '--apply'], { GITHUB_REPOSITORY: repository }, streams);
    expect(calls.filter((call) => call.startsWith('POST'))).toEqual([
      `POST ${base}/issues/1/labels`,
      `POST ${base}/issues/1/comments`,
    ]);
    expect(output).toEqual([
      '2 issues are left for a later run: GitHub refused a write over a rate limit: ' +
        'Error: secondary rate limit\n',
    ]);
    expect(process.exitCode).toBeUndefined();
  });
});

describe('a refused label', () => {
  it('writes no comment for it and leaves it to a later run', () => {
    mergedPullRequests();
    responses.set(open, [{ number: 1, labels: [] }]);
    failing.set(`POST ${base}/issues/1/labels`, 'secondary rate limit');
    main(['label', '--apply'], { GITHUB_REPOSITORY: repository }, streams);
    expect(calls.filter((call) => call.startsWith('POST'))).toEqual([
      `POST ${base}/issues/1/labels`,
    ]);
  });
});

describe('close mode', () => {
  const labelled = page(
    `${base}/issues?state=open&sort=created&direction=asc&labels=${encodeURIComponent(label)}`,
  );

  function stillOpen(numbers: readonly number[], ...others: string[]): void {
    const labels = [label, ...others].map((name) => ({ name }));
    responses.set(
      labelled,
      numbers.map((number) => ({ number })),
    );
    for (const number of numbers) {
      responses.set(`GET ${base}/issues/${String(number)}`, { state: 'open', labels });
    }
  }

  function fixedOnMain(numbers: readonly number[]): void {
    stillOpen(numbers);
    responses.set(merged, [pullRequest(40, '', 'aaa', '2026-12-18')]);
    history.main.add('aaa');
    responses.set(
      comments(),
      commentsOn(...numbers.map((number) => [number, comment(40)] as const)),
    );
  }

  const patches = () => calls.filter((call) => call.startsWith('PATCH'));

  it('closes labelled issues whose fixes are all on main and flags the rest', () => {
    stillOpen([5, 6, 7, 8, 9], 'kept');
    responses.set(
      comments(),
      commentsOn(
        [5, comment(40)],
        [6, comment(40)],
        [6, comment(41)],
        [8, comment(42)],
        [9, comment(43)],
      ),
    );
    responses.set(merged, [
      pullRequest(40, '', 'aaa', '2026-12-18'),
      pullRequest(41, '', 'bbb', '2026-12-18'),
    ]);
    responses.set(`GET ${base}/issues/42`, { number: 42 });
    responses.set(`GET ${base}/issues/43`, { number: 43, pull_request: {} });
    responses.set(`GET ${base}/pulls/43`, { number: 43, merged_at: null, merge_commit_sha: 'aaa' });
    history.main.add('aaa');
    main(['close', '--apply'], { GITHUB_REPOSITORY: repository }, streams);
    expect(output).toEqual([
      '#5: on main through #40\n',
      '#7: labelled without a "Fixed on `integration` by #N" comment, check by hand\n',
      '#8: names #42, not a merged pull request, check by hand\n',
      '#9: names #43, not a merged pull request, check by hand\n',
      'Closed 1 of 5 labelled issues\n',
    ]);
    expect(patches()).toEqual([`PATCH ${base}/issues/5`]);
    expect(bodies).toEqual([{ state: 'closed', state_reason: 'completed', labels: ['kept'] }]);
  });

  it('closes up to the write limit, and the next run closes only what is left', () => {
    const numbers = Array.from({ length: 401 }, (_, index) => index + 100);
    fixedOnMain(numbers);
    main(['close', '--apply'], { GITHUB_REPOSITORY: repository }, streams);
    expect(patches()).toHaveLength(400);
    expect(output.slice(-2)).toEqual([
      'Closed 400 of 401 labelled issues\n',
      '1 issues are left for a later run: a run writes at most 400 times\n',
    ]);
    const closed = new Set(patches().map((call) => Number(call.split('/').at(-1))));
    calls.length = 0;
    stillOpen(numbers.filter((number) => !closed.has(number)));
    main(['close', '--apply'], { GITHUB_REPOSITORY: repository }, streams);
    expect(patches()).toEqual([`PATCH ${base}/issues/500`]);
  });

  it('keeps an issue open that a pull request still to reach main also fixes', () => {
    fixedOnMain([5]);
    responses.set(merged, [
      pullRequest(40, '', 'aaa', '2026-12-18'),
      pullRequest(44, 'Fixes #5', 'ccc', '2026-12-19'),
    ]);
    history.merges.set('ccc', []);
    main(['close', '--apply'], { GITHUB_REPOSITORY: repository }, streams);
    expect(patches()).toEqual([]);
    expect(output).toEqual([
      '#5: stays open for #44, not on main yet\n',
      'Closed 0 of 1 labelled issues\n',
    ]);
  });

  it('names every pull request still to reach main that an issue waits on', () => {
    fixedOnMain([5]);
    responses.set(merged, [
      pullRequest(40, '', 'aaa', '2026-12-18'),
      pullRequest(44, 'Fixes #5', 'ccc', '2026-12-19'),
      pullRequest(45, 'Fixes #5', 'ddd', '2026-12-19'),
    ]);
    history.merges.set('ccc', []);
    history.merges.set('ddd', []);
    main(['close', '--apply'], { GITHUB_REPOSITORY: repository }, streams);
    expect(output[0]).toBe('#5: stays open for #44, #45, not on main yet\n');
  });

  it('closes through a merged pull request that did not go into integration', () => {
    stillOpen([5]);
    responses.set(comments(), commentsOn([5, comment(43)]));
    responses.set(`GET ${base}/issues/43`, { number: 43, pull_request: {} });
    const found = pullRequest(43, '', 'aaa', '2026-12-18');
    responses.set(`GET ${base}/pulls/43`, found);
    history.main.add('aaa');
    main(['close', '--apply'], { GITHUB_REPOSITORY: repository }, streams);
    expect(patches()).toEqual([`PATCH ${base}/issues/5`]);
  });

  it.each([
    ['closed meanwhile', { state: 'closed', labels: [{ name: label }] }],
    ['no longer labelled', { state: 'open', labels: [] }],
  ])('leaves an issue that was %s as it is', (_name, issue) => {
    fixedOnMain([5]);
    responses.set(`GET ${base}/issues/5`, issue);
    main(['close', '--apply'], { GITHUB_REPOSITORY: repository }, streams);
    expect(patches()).toEqual([]);
    expect(output).toEqual(['Closed 0 of 1 labelled issues\n']);
  });

  it('reads nothing more when no issue is labelled', () => {
    main(['close', '--apply'], { GITHUB_REPOSITORY: repository }, streams);
    expect(calls).toEqual([labelled]);
    expect(output).toEqual([]);
  });

  it('changes nothing in a dry run, counting past the write limit', () => {
    fixedOnMain(Array.from({ length: 401 }, (_, index) => index + 100));
    main(['close'], { GITHUB_REPOSITORY: repository }, streams);
    expect(patches()).toEqual([]);
    expect(output.at(-1)).toBe('Would close 401 of 401 labelled issues\n');
  });

  it('reports a failing issue and goes on', () => {
    fixedOnMain([5, 10]);
    failing.set(`PATCH ${base}/issues/5`, 'gh failed');
    main(['close', '--apply'], { GITHUB_REPOSITORY: repository }, streams);
    expect(patches()).toEqual([`PATCH ${base}/issues/5`, `PATCH ${base}/issues/10`]);
    expect(errors).toEqual(['#5 failed: Error: gh failed\n']);
    expect(process.exitCode).toBe(1);
  });
});

describe('usage', () => {
  it('exits 2 on an unknown mode', () => {
    main(['other'], {}, streams);
    expect(errors).toEqual([
      'Usage: node scripts/release/fixed-on-integration/cli.mts label|close [--apply]\n',
    ]);
    expect(process.exitCode).toBe(2);
  });
});

describe('github paging', () => {
  it('reads every full page, and stops where the caller says', () => {
    const client = github.gitHub(repository);
    const full = Array.from({ length: 100 }, (_, index) => ({ number: index }));
    responses.set('GET list?per_page=100&page=1', full);
    responses.set('GET list?per_page=100&page=2', [{ number: 100 }]);
    expect(github.pages(client, 'list')).toHaveLength(101);
    expect(github.pages(client, 'list', () => false)).toHaveLength(100);
  });

  it('fails instead of dropping what is past the last page it reads', () => {
    const client = github.gitHub(repository);
    const full = Array.from({ length: 100 }, () => 0);
    for (const number of Array.from({ length: 1000 }, (_, index) => index + 1)) {
      responses.set(`GET long?per_page=100&page=${String(number)}`, full);
    }
    expect(() => github.pages(client, 'long')).toThrow('long has more than 1000 pages');
  });

  it('goes on from the last comment when one window of pages is full', () => {
    const client = github.gitHub(repository);
    const comment = (id: number) => ({
      id,
      issue_url: `x/${String(id % 2)}`,
      body: String(id),
      updated_at: `t${String(id)}`,
    });
    const route = `GET ${base}/issues/comments?sort=updated&direction=asc`;
    for (const number of Array.from({ length: 100 }, (_, index) => index + 1)) {
      const first = (number - 1) * 100;
      responses.set(
        `${route}&per_page=100&page=${String(number)}`,
        Array.from({ length: 100 }, (_, index) => comment(first + index)),
      );
    }
    responses.set(`${route}&since=t9999&per_page=100&page=1`, [comment(9999), comment(10_000)]);
    const found = github.commentsByIssue(client);
    expect([...found.values()].flat()).toHaveLength(10_001);
  });

  it('fails when a full window of comments shares one update time', () => {
    const client = github.gitHub(repository);
    const full = Array.from({ length: 100 }, (_, id) => ({ id, updated_at: 'same' }));
    const route = `GET ${base}/issues/comments?sort=updated&direction=asc`;
    for (const number of Array.from({ length: 100 }, (_, index) => index + 1)) {
      responses.set(`${route}&per_page=100&page=${String(number)}`, full);
      responses.set(`${route}&since=same&per_page=100&page=${String(number)}`, full);
    }
    expect(() => github.commentsByIssue(client)).toThrow('updated at same');
  });

  it('reads search pages until a short one', () => {
    const client = github.gitHub(repository);
    const items = Array.from({ length: 100 }, () => ({ created_at: '2026-12-01' }));
    responses.set('GET search/issues page=1', { items });
    responses.set('GET search/issues page=2', { items: [{ created_at: '2026-12-02' }] });
    expect(github.mainMergeOpenTimes(client)).toHaveLength(101);
  });
});
