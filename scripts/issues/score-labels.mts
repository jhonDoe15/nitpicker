import { execFileSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';
import { scoreLabelChange, type LabelChange } from './score.mts';
import { rank, type Node, type Ranked } from './share.mts';

const PAGE_SIZE = 100;
const MAX_PAGES = 100;
const GH_TIMEOUT_MS = 120_000;
const GH_MAX_BUFFER_BYTES = 64 * 1024 * 1024;

export type Issue = {
  readonly number: number;
  readonly state: string;
  readonly pullRequest: boolean;
  readonly labels: readonly string[];
  readonly repositoryUrl: string;
  readonly blockedBy: number;
};

export type Api = {
  readonly get: (path: string) => unknown;
  readonly addLabels: (issue: number, labels: readonly string[]) => void;
  readonly removeLabel: (issue: number, label: string) => void;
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
  };
}

function pages(api: Api, path: string): Issue[] {
  const separator = path.includes('?') ? '&' : '?';
  const items: Issue[] = [];
  Array.from({ length: MAX_PAGES }, (_, index) => index + 1).some((page) => {
    const batch = api.get(`${path}${separator}per_page=${String(PAGE_SIZE)}&page=${String(page)}`);
    const list: unknown[] = Array.isArray(batch) ? batch : [];
    for (const item of list) {
      const issue = toIssue(item);
      if (issue) {
        items.push(issue);
      }
    }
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

export function nodes(api: Api, repository: string): Node[] {
  return pages(api, `repos/${repository}/issues?state=open`)
    .filter((issue) => !issue.pullRequest)
    .map((issue) => ({
      number: issue.number,
      labels: issue.labels,
      blockedBy: openBlockers(api, repository, issue),
    }));
}

export function plan(graph: readonly Node[], share?: number): Planned[] {
  const ranked = rank(graph, share);
  return graph.flatMap((node) => {
    const scored = ranked.get(node.number);
    return scored ? [{ ...scored, ...scoreLabelChange(node.labels, scored.score) }] : [];
  });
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

function describe(change: Planned): string {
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
  const planned = plan(nodes(api, options.repository));
  const changed = planned.filter(hasChange);
  for (const change of planned.filter(worthReporting)) {
    log(describe(change));
  }
  for (const change of options.apply ? changed : []) {
    apply(api, change);
  }
  const verb = options.apply ? 'relabelled' : 'to relabel';
  log(`${String(planned.length)} issues checked, ${String(changed.length)} ${verb}`);
  return planned;
}

function gh(args: readonly string[]): string {
  return execFileSync('gh', ['api', ...args], {
    encoding: 'utf8',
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
  };
}

export function parseArguments(args: readonly string[], environment: NodeJS.ProcessEnv): Options {
  const repository = environment['GITHUB_REPOSITORY'] ?? 'jhonDoe15/nitpicker';
  return { repository, apply: args.includes('--apply') };
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const options = parseArguments(process.argv.slice(2), process.env);
  run(ghApi(options.repository), options, (line) => {
    process.stdout.write(`${line}\n`);
  });
}
