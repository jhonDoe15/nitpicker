import { execFileSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';
import { scoreLabelChange, type LabelChange } from './score.mts';
import { rank, type Node, type Ranked } from './share.mts';

export type Issue = {
  readonly number: number;
  readonly state: string;
  readonly pull_request?: unknown;
  readonly labels: readonly { readonly name: string }[];
  readonly repository_url?: string;
  readonly issue_dependencies_summary?: { readonly blocked_by?: number };
};

export type Api = {
  readonly get: <T>(path: string) => T;
  readonly addLabels: (issue: number, labels: readonly string[]) => void;
  readonly removeLabel: (issue: number, label: string) => void;
};

export type Planned = LabelChange & Ranked;

function pages<T>(api: Api, path: string): T[] {
  const items: T[] = [];
  for (let page = 1; ; page += 1) {
    const separator = path.includes('?') ? '&' : '?';
    const batch = api.get<T[]>(`${path}${separator}per_page=100&page=${page}`);
    items.push(...batch);
    if (batch.length < 100) return items;
  }
}

function sameRepository(issue: Issue, repository: string): boolean {
  return (issue.repository_url ?? '').toLowerCase().endsWith(`/repos/${repository.toLowerCase()}`);
}

function openBlockers(api: Api, repository: string, issue: Issue): number[] {
  if ((issue.issue_dependencies_summary?.blocked_by ?? 0) === 0) return [];
  return pages<Issue>(api, `repos/${repository}/issues/${issue.number}/dependencies/blocked_by`)
    .filter((blocker) => blocker.state === 'open' && sameRepository(blocker, repository))
    .map((blocker) => blocker.number);
}

export function nodes(api: Api, repository: string): Node[] {
  const open = pages<Issue>(api, `repos/${repository}/issues?state=open`).filter(
    (issue) => !issue.pull_request,
  );
  return open.map((issue) => ({
    number: issue.number,
    labels: issue.labels.map((label) => label.name),
    blockedBy: openBlockers(api, repository, issue),
  }));
}

export function plan(graph: readonly Node[], share?: number): Planned[] {
  const ranked = rank(graph, share);
  return graph.map((node) => {
    const scored = ranked.get(node.number) as Ranked;
    return { ...scored, ...scoreLabelChange(node.labels, scored.score) };
  });
}

function describe(change: Planned): string {
  const parts = [
    `#${change.number}`,
    change.score === undefined ? 'unscored' : change.score.toFixed(4),
  ];
  if (change.boost > 0) parts.push(`(${change.boost.toFixed(4)} from blocked issues)`);
  if (change.add.length > 0) parts.push(`add ${change.add.join(', ')}`);
  if (change.remove.length > 0) parts.push(`remove ${change.remove.join(', ')}`);
  if (change.missing.length > 0) parts.push(`missing ${change.missing.join(', ')}`);
  if (change.conflicts.length > 0) parts.push(`several ${change.conflicts.join(', ')} labels`);
  return parts.join('  ');
}

export type Options = { readonly repository: string; readonly apply: boolean };

export function run(api: Api, options: Options, log: (line: string) => void): Planned[] {
  const planned = plan(nodes(api, options.repository));
  const changed = planned.filter((change) => change.add.length > 0 || change.remove.length > 0);
  for (const change of planned) {
    if (
      change.add.length + change.remove.length + change.missing.length + change.conflicts.length >
      0
    ) {
      log(describe(change));
    }
  }
  if (options.apply) {
    for (const change of changed) {
      if (change.add.length > 0) api.addLabels(change.number, change.add);
      for (const label of change.remove) api.removeLabel(change.number, label);
    }
  }
  log(
    `${planned.length} issues checked, ${changed.length} ${options.apply ? 'relabelled' : 'to relabel'}`,
  );
  return planned;
}

function gh(args: readonly string[]): string {
  return execFileSync('gh', ['api', ...args], { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
}

export function ghApi(repository: string): Api {
  return {
    get: <T,>(path: string) => JSON.parse(gh([path])) as T,
    addLabels: (issue, labels) => {
      const fields = labels.flatMap((label) => ['-f', `labels[]=${label}`]);
      gh(['-X', 'POST', `repos/${repository}/issues/${issue}/labels`, ...fields]);
    },
    removeLabel: (issue, label) => {
      gh([
        '-X',
        'DELETE',
        `repos/${repository}/issues/${issue}/labels/${encodeURIComponent(label)}`,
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
  run(ghApi(options.repository), options, (line) => console.log(line));
}
