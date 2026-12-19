import { writeSync } from 'node:fs';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const responses = new Map<string, unknown>();
const calls: string[] = [];

function keyOf(args: readonly string[]): string {
  const route = args.at(-1) ?? '';
  const methodIndex = args.indexOf('-X');
  const method = methodIndex === -1 ? 'GET' : (args[methodIndex + 1] ?? 'GET');
  const page = args.find((arg) => arg.startsWith('page='));
  return [method, route, page].filter((part) => part !== undefined).join(' ');
}

vi.mock('node:child_process', () => ({
  execFileSync: (
    _command: string,
    args: readonly string[],
    options: { stdio: [unknown, number, unknown] },
  ) => {
    const key = keyOf(args);
    calls.push(key);
    if (key.includes('boom')) {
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

beforeEach(() => {
  responses.clear();
  calls.length = 0;
  output = [];
  errors = [];
  process.exitCode = undefined;
  vi.spyOn(process.stdout, 'write').mockImplementation((text) => output.push(String(text)) > 0);
  vi.spyOn(process.stderr, 'write').mockImplementation((text) => errors.push(String(text)) > 0);
});

afterEach(() => {
  vi.restoreAllMocks();
  process.exitCode = undefined;
});

function mergedPullRequests(): void {
  responses.set('GET search/issues page=1', { items: [{ created_at: '2026-12-10T00:00:00Z' }] });
  responses.set(page(`${base}/pulls?state=closed&base=integration&sort=updated&direction=desc`), [
    {
      number: 30,
      title: 'Fix things',
      body: 'Fixes #1, #2 and #3',
      merged_at: '2026-12-15T00:00:00Z',
      updated_at: '2026-12-16',
    },
    {
      number: 31,
      title: 'Old',
      body: 'Fixes #9',
      merged_at: '2026-12-15T00:00:00Z',
      updated_at: '2026-12-16',
    },
    {
      number: 32,
      title: 'Closed unmerged',
      body: 'Fixes #8',
      merged_at: null,
      updated_at: '2026-12-16',
    },
  ]);
  responses.set(`GET ${base}/pulls/30`, { merged_at: '2026-12-15', merge_commit_sha: 'abc' });
  responses.set(`GET ${base}/compare/main...abc`, { status: 'diverged' });
  responses.set(`GET ${base}/pulls/31`, { merged_at: '2026-12-15', merge_commit_sha: 'def' });
  responses.set(`GET ${base}/compare/main...def`, { status: 'behind' });
  responses.set(page(`${base}/pulls/30/commits`), [
    { commit: { message: 'Fix the last one (#4)\n\nFixes #4' } },
  ]);
}

describe('label mode', () => {
  it('labels and comments the open issues a pending pull request fixes, once', () => {
    mergedPullRequests();
    responses.set(`GET ${base}/issues/1`, { state: 'open', labels: [] });
    responses.set(`GET ${base}/issues/2`, { state: 'open', labels: [{ name: label }] });
    responses.set(`GET ${base}/issues/3`, { state: 'closed', labels: [] });
    responses.set(`GET ${base}/issues/4`, { state: 'open', labels: [{ name: label }] });
    responses.set(page(`${base}/issues/1/comments`), []);
    responses.set(page(`${base}/issues/2/comments`), [{ body: 'unrelated' }]);
    responses.set(page(`${base}/issues/4/comments`), [{ body: comment(30) }]);
    main(['label', '--apply'], { GITHUB_REPOSITORY: repository });
    expect(output).toEqual(['#1: fixed by #30\n', '#2: fixed by #30\n']);
    expect(calls.filter((call) => call.startsWith('POST'))).toEqual([
      `POST ${base}/issues/1/labels`,
      `POST ${base}/issues/1/comments`,
      `POST ${base}/issues/2/comments`,
    ]);
  });

  it('only reports in a dry run', () => {
    mergedPullRequests();
    responses.set(`GET ${base}/issues/1`, { state: 'open', labels: [] });
    responses.set(`GET ${base}/issues/3`, { state: 'open', labels: [], pull_request: {} });
    responses.set(`GET ${base}/issues/4`, { state: 'open', labels: [] });
    responses.set(page(`${base}/issues/1/comments`), []);
    responses.set(page(`${base}/issues/4/comments`), []);
    responses.set(`GET ${base}/issues/2`, undefined);
    main(['label'], { GITHUB_REPOSITORY: repository });
    expect(output).toEqual(['#1: fixed by #30 (dry run)\n', '#4: fixed by #30 (dry run)\n']);
    expect(calls.some((call) => call.startsWith('POST'))).toBe(false);
  });
});

describe('close mode', () => {
  const labelled = page(`${base}/issues?state=open&labels=${encodeURIComponent(label)}`);

  it('closes labelled issues whose fixes are all on main and flags those without a comment', () => {
    responses.set(labelled, [
      { number: 5, state: 'open' },
      { number: 6, state: 'open' },
      { number: 7, state: 'open' },
      { number: 8, state: 'open', pull_request: {} },
      { number: 9, state: 'boom' },
    ]);
    responses.set(page(`${base}/issues/5/comments`), [{ body: comment(40) }]);
    responses.set(page(`${base}/issues/6/comments`), [{ body: comment(41) }]);
    responses.set(page(`${base}/issues/7/comments`), []);
    responses.set(`GET ${base}/pulls/40`, { merged_at: '2026-12-18', merge_commit_sha: 'aaa' });
    responses.set(`GET ${base}/compare/main...aaa`, { status: 'identical' });
    responses.set(`GET ${base}/pulls/41`, { merged_at: '', merge_commit_sha: '' });
    main(['close', '--apply'], { GITHUB_REPOSITORY: repository });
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
    responses.set(labelled, [
      { number: 5, state: 'open' },
      { number: 10, state: 'open' },
    ]);
    responses.set(page(`${base}/issues/5/comments`), [{ body: comment(40) }]);
    responses.set(`GET ${base}/pulls/40`, { merged_at: '2026-12-18', merge_commit_sha: 'aaa' });
    responses.set(`GET ${base}/compare/main...aaa`, { status: 'behind' });
    responses.set(page(`${base}/issues/10/comments`), [{ body: comment(50) }]);
    responses.set(`GET ${base}/pulls/50`, { merged_at: '2026-12-18', merge_commit_sha: 'boom' });
    main(['close'], { GITHUB_REPOSITORY: repository });
    expect(output).toEqual(['#5: on main through #40 (dry run)\n']);
    expect(errors).toEqual(['#10 failed: Error: gh failed\n']);
    expect(process.exitCode).toBe(1);
  });
});

describe('usage', () => {
  it('exits 2 on an unknown mode', () => {
    main(['other'], {});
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

  it('reads search pages until a short one', () => {
    const client = github.gitHub(repository);
    const items = Array.from({ length: 100 }, () => ({ created_at: '2026-12-01' }));
    responses.set('GET search/issues page=1', { items });
    responses.set('GET search/issues page=2', { items: [{ created_at: '2026-12-02' }] });
    expect(github.mainMergeOpenTimes(client)).toHaveLength(101);
  });
});
