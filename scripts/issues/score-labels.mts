import { execFileSync } from 'node:child_process';
import { appendAll } from '../../shared/lists/lists.mts';
import {
  fieldChanges,
  SCORE_FIELD,
  storedScore,
  WRITES_PER_RUN,
  type FieldChange,
  type StoredScore,
} from './field/score-field.mts';
import { scoreLabelChange, type LabelChange } from './score.mts';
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
  readonly storedScore: StoredScore | undefined;
};

export type Api = {
  readonly get: (path: string) => unknown;
  readonly addLabels: (issue: number, labels: readonly string[]) => void;
  readonly removeLabel: (issue: number, label: string) => void;
  readonly writeScore: (change: FieldChange) => void;
};

export type Planned = LabelChange & Ranked;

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

function syncScores(
  api: Api,
  options: Options,
  issues: readonly Issue[],
  planned: readonly Planned[],
): string {
  const stored = new Map(
    issues.flatMap((issue) =>
      issue.storedScore === undefined ? [] : [[issue.number, issue.storedScore] as const],
    ),
  );
  const changes = fieldChanges(planned, stored);
  if (changes === undefined) {
    return `no open issue has a ${SCORE_FIELD} field value, so exact scores are not written`;
  }
  const batch = options.apply ? changes.slice(0, WRITES_PER_RUN) : [];
  for (const change of batch) {
    api.writeScore(change);
  }
  return `${String(changes.length)} exact scores out of date, ${String(batch.length)} written`;
}

export function plan(graph: readonly Node[], share?: number): Planned[] {
  return [...rank(graph, share).values()].map((scored) => ({
    ...scored,
    ...scoreLabelChange(scored.labels, scored.score),
  }));
}

function notes(change: Planned): string[] {
  return [
    change.boost > 0 ? `(${change.boost.toFixed(4)} from blocked issues)` : '',
    change.add.length > 0 ? `add ${change.add.join(', ')}` : '',
    change.remove.length > 0 ? `remove ${change.remove.join(', ')}` : '',
    change.missing.length > 0 ? `missing ${change.missing.join(', ')}` : '',
    change.conflicts.length > 0 ? `several ${change.conflicts.join(', ')} labels` : '',
  ].filter((note) => note !== '');
}

function summary(change: Planned): string {
  const score = change.score === undefined ? 'unscored' : change.score.toFixed(4);
  return [`#${String(change.number)}`, score, ...notes(change)].join('  ');
}

function worthReporting(change: Planned): boolean {
  return (
    change.add.length + change.remove.length + change.missing.length + change.conflicts.length > 0
  );
}

function hasChange(change: Planned): boolean {
  return change.add.length > 0 || change.remove.length > 0;
}

function apply(api: Api, change: Planned): void {
  if (change.add.length > 0) {
    api.addLabels(change.number, change.add);
  }
  for (const label of change.remove) {
    api.removeLabel(change.number, label);
  }
}

export type Options = { readonly repository: string; readonly apply: boolean };

export function run(api: Api, options: Options, log: (line: string) => void): Planned[] {
  const issues = openIssues(api, options.repository);
  const planned = plan(nodes(api, options.repository, issues));
  const changed = planned.filter(hasChange);
  for (const change of planned.filter(worthReporting)) {
    log(summary(change));
  }
  for (const change of options.apply ? changed : []) {
    apply(api, change);
  }
  const verb = options.apply ? 'relabelled' : 'to relabel';
  log(`${String(planned.length)} issues checked, ${String(changed.length)} ${verb}`);
  log(syncScores(api, options, issues, planned));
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
    addLabels: (issue, labels) => {
      const fields = labels.flatMap((label) => ['-f', `labels[]=${label}`]);
      gh(['-X', 'POST', `repos/${repository}/issues/${String(issue)}/labels`, ...fields]);
    },
    removeLabel: (issue, label) => {
      gh([
        '-X',
        'DELETE',
        `repos/${repository}/issues/${String(issue)}/labels/${encodeURIComponent(label)}`,
      ]);
    },
    writeScore: ({ number, fieldId, value }) => {
      const path = `repos/${repository}/issues/${String(number)}/issue-field-values`;
      if (value === undefined) {
        gh(['-X', 'DELETE', `${path}/${String(fieldId)}`]);
      } else {
        const body = { issue_field_values: [{ field_id: fieldId, value }] };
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
