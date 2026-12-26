import { execFileSync } from 'node:child_process';
import { appendAll } from '../../shared/lists/lists.mts';
import {
  fieldChanges,
  SCORE_FIELD_ID,
  storedScore,
  writeScores,
  type FieldChange,
} from './field/score-field.mts';
import { rank, type Node, type Ranked } from './share.mts';

const PAGE_SIZE = 100;
const MAX_PAGES = 100;
const GH_TIMEOUT_MS = 120_000;
const GH_MAX_BUFFER_BYTES = 64 * 1024 * 1024;
const WRITE_PAUSE_MS = 1000;

export type Issue = {
  readonly number: number;
  readonly state: string;
  readonly pullRequest: boolean;
  readonly labels: readonly string[];
  readonly repositoryUrl: string;
  readonly blockedBy: number;
  readonly storedScore: number | undefined;
};

export type Api = {
  readonly get: (path: string) => unknown;
  readonly writeScore: (change: FieldChange) => void;
};

function field(value: unknown, key: string): unknown {
  return typeof value === 'object' && value !== null ? Reflect.get(value, key) : undefined;
}

function labelNames(value: unknown): string[] {
  if (!Array.isArray(value)) {
    return [];
  }
  return value.flatMap((label: unknown) => {
    const name = field(label, 'name');
    return typeof name === 'string' ? [name] : [];
  });
}

export function toIssue(value: unknown): Issue | undefined {
  const number = field(value, 'number');
  const state = field(value, 'state');
  if (typeof number !== 'number' || typeof state !== 'string') {
    return undefined;
  }
  const repositoryUrl = field(value, 'repository_url');
  const blockedBy = field(field(value, 'issue_dependencies_summary'), 'blocked_by');
  return {
    number,
    state,
    pullRequest: field(value, 'pull_request') !== undefined,
    labels: labelNames(field(value, 'labels')),
    repositoryUrl: typeof repositoryUrl === 'string' ? repositoryUrl : '',
    blockedBy: typeof blockedBy === 'number' ? blockedBy : 0,
    storedScore: storedScore(field(value, 'issue_field_values')),
  };
}

function pages(api: Api, path: string): Issue[] {
  const separator = path.includes('?') ? '&' : '?';
  const items: Issue[] = [];
  Array.from({ length: MAX_PAGES }, (_, index) => index + 1).some((page) => {
    const batch = api.get(`${path}${separator}per_page=${String(PAGE_SIZE)}&page=${String(page)}`);
    const list: unknown[] = Array.isArray(batch) ? batch : [];
    appendAll(
      items,
      list.map(toIssue).filter((issue) => issue !== undefined),
    );
    return list.length < PAGE_SIZE;
  });
  return items;
}

function openBlockers(api: Api, repository: string, issue: Issue): number[] {
  if (issue.blockedBy === 0) {
    return [];
  }
  const suffix = `/repos/${repository.toLowerCase()}`;
  return pages(api, `repos/${repository}/issues/${String(issue.number)}/dependencies/blocked_by`)
    .filter(
      (blocker) => blocker.state === 'open' && blocker.repositoryUrl.toLowerCase().endsWith(suffix),
    )
    .map((blocker) => blocker.number);
}

function openIssues(api: Api, repository: string): Issue[] {
  return pages(api, `repos/${repository}/issues?state=open`).filter((issue) => !issue.pullRequest);
}

function nodes(api: Api, repository: string, issues: readonly Issue[]): Node[] {
  return issues.map((issue) => ({
    number: issue.number,
    labels: issue.labels,
    blockedBy: openBlockers(api, repository, issue),
  }));
}

export function plan(graph: readonly Node[], share?: number): Ranked[] {
  return [...rank(graph, share).values()];
}

function notes(ranked: Ranked): string[] {
  return [
    ranked.boost > 0 ? `(${ranked.boost.toFixed(4)} from blocked issues)` : '',
    ranked.missing.length > 0 ? `missing ${ranked.missing.join(', ')}` : '',
    ranked.conflicts.length > 0 ? `several ${ranked.conflicts.join(', ')} labels` : '',
  ].filter((note) => note !== '');
}

function summary(ranked: Ranked): string {
  const score = ranked.score === undefined ? 'unscored' : ranked.score.toFixed(6);
  return [`#${String(ranked.number)}`, score, ...notes(ranked)].join('  ');
}

function storedScores(issues: readonly Issue[]): Map<number, number> {
  return new Map(
    issues.flatMap((issue) =>
      issue.storedScore === undefined ? [] : [[issue.number, issue.storedScore] as const],
    ),
  );
}

export type Options = { readonly repository: string; readonly apply: boolean };

export function run(api: Api, options: Options, log: (line: string) => void): Ranked[] {
  const issues = openIssues(api, options.repository);
  const planned = plan(nodes(api, options.repository, issues));
  const changes = fieldChanges(planned, storedScores(issues));
  const changed = new Set(changes.map((change) => change.number));
  for (const ranked of planned) {
    if (changed.has(ranked.number) || ranked.missing.length + ranked.conflicts.length > 0) {
      log(summary(ranked));
    }
  }
  const written = options.apply ? writeScores(changes, api.writeScore) : 0;
  log(
    `${String(planned.length)} issues checked, ${String(changes.length)} scores out of date, ${String(written)} written`,
  );
  return planned;
}

function gh(args: readonly string[], input?: string): string {
  return execFileSync('gh', ['api', ...args], {
    encoding: 'utf8',
    input,
    maxBuffer: GH_MAX_BUFFER_BYTES,
    timeout: GH_TIMEOUT_MS,
  });
}

export function ghApi(repository: string): Api {
  return {
    get: (path): unknown => JSON.parse(gh([path])),
    writeScore: ({ number, value }) => {
      const path = `repos/${repository}/issues/${String(number)}/issue-field-values`;
      if (value === undefined) {
        gh(['-X', 'DELETE', `${path}/${String(SCORE_FIELD_ID)}`]);
      } else {
        const body = { issue_field_values: [{ field_id: SCORE_FIELD_ID, value }] };
        gh(['-X', 'POST', path, '--input', '-'], JSON.stringify(body));
      }
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, WRITE_PAUSE_MS);
    },
  };
}

export function parseArguments(args: readonly string[], environment: NodeJS.ProcessEnv): Options {
  const repository = environment['GITHUB_REPOSITORY'] ?? 'jhonDoe15/nitpicker';
  return { repository, apply: args.includes('--apply') };
}
