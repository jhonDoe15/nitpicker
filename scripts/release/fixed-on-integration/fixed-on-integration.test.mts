import { writeSync } from 'node:fs';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const responses = new Map<string, unknown>();
const calls: string[] = [];
const failing = new Set<string>();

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

vi.mock('./history/history.mts', () => ({
  localHistory: () => ({
    onMain: (commit: string) => history.main.has(commit),
    messagesOfMerge: (commit: string) => history.merges.get(commit),
  }),
}));

vi.mock('node:child_process', () => ({
  execFileSync: (
    _command: string,
    args: readonly string[],
    options: { stdio: [unknown, number, unknown] },
  ) => {
    const key = keyOf(args);
    calls.push(key);
    if (failing.has(key)) {
      throw new Error('gh failed');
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
  out: { write: (text: string) => output.push(text) },
  err: { write: (text: string) => errors.push(text) },
};

beforeEach(() => {
  responses.clear();
  calls.length = 0;
  failing.clear();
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

let commentCount = 0;

function commentOn(issue: number, body: string): object {
  commentCount += 1;
  const url = `https://api.github.com/${base}/issues/${String(issue)}`;
  return { id: commentCount, issue_url: url, body };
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
    responses.set(comments('&since=2026-12-07T00:00:00Z'), [
      commentOn(2, 'unrelated'),
      commentOn(4, comment(30)),
    ]);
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
    responses.set(comments('&since=2026-12-07T00:00:00Z'), [commentOn(2, comment(30))]);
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

describe('close mode', () => {
  const labelled = page(
    `${base}/issues?state=open&sort=created&direction=asc&labels=${encodeURIComponent(label)}`,
  );

  it('closes labelled issues whose fixes are all on main and flags those without a comment', () => {
    responses.set(labelled, [{ number: 5 }, { number: 6 }, { number: 7 }, { number: 8 }]);
    responses.set(comments(), [
      commentOn(5, comment(40)),
      commentOn(6, comment(40)),
      commentOn(6, comment(41)),
      commentOn(8, comment(42)),
    ]);
    responses.set(merged, [
      pullRequest(40, '', 'aaa', '2026-12-18'),
      pullRequest(41, '', 'bbb', '2026-12-18'),
    ]);
    responses.set(`GET ${base}/pulls/42`, { merged_at: '', merge_commit_sha: 'aaa' });
    history.main.add('aaa');
    main(['close', '--apply'], { GITHUB_REPOSITORY: repository }, streams);
    expect(output).toEqual([
      '#5: on main through #40\n',
      '#7: labelled without a "Fixed on `integration` by #N" comment, check by hand\n',
    ]);
    expect(calls.filter((call) => !call.startsWith('GET'))).toEqual([
      `PATCH ${base}/issues/5`,
      `DELETE ${base}/issues/5/labels/${encodeURIComponent(label)}`,
    ]);
  });

  it('changes nothing in a dry run and reports a failing issue', () => {
    responses.set(labelled, [{ number: 5 }, { number: 10 }]);
    responses.set(comments(), [commentOn(5, comment(40)), commentOn(10, comment(50))]);
    responses.set(merged, [pullRequest(40, '', 'aaa', '2026-12-18')]);
    history.main.add('aaa');
    const route = `GET ${base}/pulls/50`;
    responses.set(route, { merged_at: '2026-12-18', merge_commit_sha: 'aaa' });
    failing.add(route);
    main(['close'], { GITHUB_REPOSITORY: repository }, streams);
    expect(output).toEqual(['#5: on main through #40 (dry run)\n']);
    expect(errors).toEqual(['#10 failed: Error: gh failed\n']);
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
    for (let number = 1; number <= 1000; number += 1) {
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
    for (let number = 1; number <= 100; number += 1) {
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

  it('reads search pages until a short one', () => {
    const client = github.gitHub(repository);
    const items = Array.from({ length: 100 }, () => ({ created_at: '2026-12-01' }));
    responses.set('GET search/issues page=1', { items });
    responses.set('GET search/issues page=2', { items: [{ created_at: '2026-12-02' }] });
    expect(github.mainMergeOpenTimes(client)).toHaveLength(101);
  });
});
