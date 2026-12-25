import { execFileSync } from 'node:child_process';
import { closeSync, mkdtempSync, openSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { appendAll } from '../../../shared/lists/lists.mts';
import {
  fieldOf,
  listOf,
  numberOr,
  optionalText,
  parseJson,
} from '../../../shared/values/readers.mts';

const PAGE_SIZE = 100;
const MAX_PAGES = 1000;
const SEARCH_PAGES = 10;
const PAGES_PER_WINDOW = 100;
const GH_TIMEOUT_MS = 60_000;

export type GitHub = { readonly repository: string; readonly scratch: string };

export type MergedPullRequest = {
  readonly number: number;
  readonly text: string;
  readonly mergedAt: string;
  readonly mergeCommit: string;
  readonly head: string;
  readonly title: string;
  readonly branch: string;
};

export function gitHub(repository: string): GitHub {
  return { repository, scratch: mkdtempSync(path.join(tmpdir(), 'fixed-on-integration-')) };
}

export function call(github: GitHub, route: string, args: readonly string[] = []): unknown {
  const file = path.join(github.scratch, 'response.json');
  const descriptor = openSync(file, 'w');
  try {
    execFileSync('gh', ['api', ...args, route], {
      stdio: ['ignore', descriptor, 'pipe'],
      timeout: GH_TIMEOUT_MS,
    });
  } finally {
    closeSync(descriptor);
  }
  const output = readFileSync(file, 'utf8');
  return output.trim() === '' ? undefined : parseJson(output);
}

export function repo(github: GitHub, rest: string): string {
  return `repos/${github.repository}/${rest}`;
}

function pageNumbers(count: number): number[] {
  return Array.from({ length: count }, (_, index) => index + 1);
}

function pageRoute(route: string, page: number): string {
  const separator = route.includes('?') ? '&' : '?';
  return `${route}${separator}per_page=${String(PAGE_SIZE)}&page=${String(page)}`;
}

function pagesUpTo(
  github: GitHub,
  route: string,
  {
    limit,
    more,
  }: { readonly limit: number; readonly more: (batch: readonly unknown[]) => boolean },
): { readonly items: unknown[]; readonly truncated: boolean } {
  const items: unknown[] = [];
  for (const page of pageNumbers(limit)) {
    const batch = listOf(call(github, pageRoute(route, page)));
    appendAll(items, batch);
    if (batch.length < PAGE_SIZE || !more(batch)) {
      return { items, truncated: false };
    }
  }
  return { items, truncated: true };
}

export function pages(
  github: GitHub,
  route: string,
  more: (batch: readonly unknown[]) => boolean = () => true,
): unknown[] {
  const { items, truncated } = pagesUpTo(github, route, { limit: MAX_PAGES, more });
  if (truncated) {
    throw new Error(`${route} has more than ${String(MAX_PAGES)} pages`);
  }
  return items;
}

export function textAt(value: unknown, key: string): string {
  return optionalText(fieldOf(value, key)) ?? '';
}

function numberAt(value: unknown, key: string): number {
  return numberOr(fieldOf(value, key), 0);
}

export function mainMergeOpenTimes(github: GitHub): string[] {
  const query = `repo:${github.repository} is:pr is:merged base:main head:integration`;
  const times: string[] = [];
  for (const page of pageNumbers(SEARCH_PAGES)) {
    const args = [
      '-X',
      'GET',
      '-f',
      `q=${query}`,
      '-f',
      `per_page=${String(PAGE_SIZE)}`,
      '-f',
      `page=${String(page)}`,
    ];
    const items = listOf(fieldOf(call(github, 'search/issues', args), 'items'));
    appendAll(
      times,
      items.map((item) => textAt(item, 'created_at')),
    );
    if (items.length < PAGE_SIZE) {
      break;
    }
  }
  return times;
}

function pullRequestFrom(item: unknown): MergedPullRequest {
  const title = textAt(item, 'title');
  return {
    number: numberAt(item, 'number'),
    text: `${title}\n${textAt(item, 'body')}`,
    mergedAt: textAt(item, 'merged_at'),
    mergeCommit: textAt(item, 'merge_commit_sha'),
    head: textAt(fieldOf(item, 'head'), 'sha'),
    title,
    branch: textAt(fieldOf(item, 'head'), 'ref'),
  };
}

export function mergedIntoIntegration(github: GitHub, since = ''): MergedPullRequest[] {
  const route = repo(github, 'pulls?state=closed&base=integration&sort=updated&direction=desc');
  const recent = pages(github, route, (batch) =>
    batch.every((item) => textAt(item, 'updated_at') >= since),
  );
  return recent
    .map(pullRequestFrom)
    .filter((pullRequest) => pullRequest.mergedAt !== '' && pullRequest.mergedAt >= since);
}

export function mergedPullRequest(github: GitHub, number: number): MergedPullRequest | undefined {
  const issue = call(github, repo(github, `issues/${String(number)}`));
  if (fieldOf(issue, 'pull_request') === undefined) {
    return undefined;
  }
  const found = pullRequestFrom(call(github, repo(github, `pulls/${String(number)}`)));
  return found.mergedAt === '' ? undefined : found;
}

export function update(github: GitHub, route: string, body: object): void {
  const file = path.join(github.scratch, 'request.json');
  writeFileSync(file, JSON.stringify(body));
  call(github, route, ['-X', 'PATCH', '--input', file]);
}

export function commitMessages(github: GitHub, pullRequest: number): string[] {
  const commits = pages(github, repo(github, `pulls/${String(pullRequest)}/commits`));
  return commits.map((entry) => textAt(fieldOf(entry, 'commit'), 'message'));
}

export function openIssues(github: GitHub, filter = ''): Map<number, unknown> {
  const route = repo(github, `issues?state=open&sort=created&direction=asc${filter}`);
  const issues = pages(github, route).filter((item) => fieldOf(item, 'pull_request') === undefined);
  return new Map(issues.map((issue) => [numberAt(issue, 'number'), issue]));
}

function laterWindow(items: readonly unknown[], from: string): string {
  const next = textAt(items.at(-1), 'updated_at');
  if (next === from) {
    throw new Error(`Too many comments were updated at ${next} to list them all`);
  }
  return next;
}

function commentsSince(github: GitHub, since: string): unknown[] {
  const found: unknown[] = [];
  const windows = [since];
  for (const from of windows) {
    const window = from === '' ? '' : `&since=${from}`;
    const route = repo(github, `issues/comments?sort=updated&direction=asc${window}`);
    const { items, truncated } = pagesUpTo(github, route, {
      limit: PAGES_PER_WINDOW,
      more: () => true,
    });
    appendAll(found, items);
    if (truncated) {
      windows.push(laterWindow(items, from));
    }
  }
  return found;
}

export function commentsByIssue(github: GitHub, since = ''): Map<number, string[]> {
  const found = new Map<number, string[]>();
  const unique = new Map(
    commentsSince(github, since).map((comment) => [numberAt(comment, 'id'), comment]),
  );
  for (const comment of unique.values()) {
    const issue = Number(textAt(comment, 'issue_url').split('/').at(-1));
    const bodies = found.get(issue) ?? [];
    bodies.push(textAt(comment, 'body'));
    found.set(issue, bodies);
  }
  return found;
}
