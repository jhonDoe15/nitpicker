import { execFileSync } from 'node:child_process';
import { closeSync, mkdtempSync, openSync, readFileSync } from 'node:fs';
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
const MAX_PAGES = 100;
const SEARCH_PAGES = 10;
const GH_TIMEOUT_MS = 60_000;

export type GitHub = { readonly repository: string; readonly scratch: string };

export type MergedPullRequest = {
  readonly number: number;
  readonly text: string;
  readonly mergedAt: string;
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

export function pages(
  github: GitHub,
  route: string,
  more: (batch: readonly unknown[]) => boolean = () => true,
): unknown[] {
  const items: unknown[] = [];
  for (const page of pageNumbers(MAX_PAGES)) {
    const batch = listOf(call(github, pageRoute(route, page)));
    appendAll(items, batch);
    if (batch.length < PAGE_SIZE || !more(batch)) {
      break;
    }
  }
  return items;
}

export function textAt(value: unknown, key: string): string {
  return optionalText(fieldOf(value, key)) ?? '';
}

export function numberAt(value: unknown, key: string): number {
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

export function mergedIntoIntegrationSince(github: GitHub, since: string): MergedPullRequest[] {
  const route = repo(github, 'pulls?state=closed&base=integration&sort=updated&direction=desc');
  const recent = pages(github, route, (batch) =>
    batch.every((item) => textAt(item, 'updated_at') >= since),
  );
  return recent
    .map((item) => ({
      number: numberAt(item, 'number'),
      text: `${textAt(item, 'title')}\n${textAt(item, 'body')}`,
      mergedAt: textAt(item, 'merged_at'),
    }))
    .filter((pullRequest) => pullRequest.mergedAt !== '' && pullRequest.mergedAt >= since);
}

export function commitMessages(github: GitHub, pullRequest: number): string[] {
  const commits = pages(github, repo(github, `pulls/${String(pullRequest)}/commits`));
  return commits.map((entry) => textAt(fieldOf(entry, 'commit'), 'message'));
}

export function onMain(github: GitHub, pullRequest: number): boolean {
  const merged = call(github, repo(github, `pulls/${String(pullRequest)}`));
  const sha = textAt(merged, 'merge_commit_sha');
  if (textAt(merged, 'merged_at') === '' || sha === '') {
    return false;
  }
  const status = textAt(call(github, repo(github, `compare/main...${sha}`)), 'status');
  return status === 'behind' || status === 'identical';
}

export function comments(github: GitHub, issue: number): string[] {
  return pages(github, repo(github, `issues/${String(issue)}/comments`)).map((comment) =>
    textAt(comment, 'body'),
  );
}
