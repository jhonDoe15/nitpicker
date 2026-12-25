import { fieldOf, listOf } from '../../../shared/values/readers.mts';
import {
  type GitHub,
  call,
  commentsByIssue,
  commitMessages,
  gitHub,
  mainMergeOpenTimes,
  mergeCommitOf,
  mergedIntoIntegration,
  openIssues,
  repo,
  textAt,
} from './github.mts';
import type { History } from './history/history.mts';
import {
  COMMENT_PREFIX,
  LABEL,
  closingReferences,
  fixedComment,
  fixingPullRequests,
  windowStart,
} from './issue-text.mts';

const USAGE_EXIT_CODE = 2;

type Writer = { write(text: string): unknown };

type Streams = { readonly out: Writer; readonly err: Writer };

type Context = Streams & { readonly history: () => History };

type Run = {
  readonly github: GitHub;
  readonly apply: boolean;
  readonly streams: Streams;
  readonly history: () => History;
};

function say(run: Run, line: string): void {
  run.streams.out.write(`${line}\n`);
}

function dryRunNote(run: Run): string {
  return run.apply ? '' : ' (dry run)';
}

function attempt(run: Run, issue: number, step: () => void): void {
  try {
    step();
  } catch (error) {
    run.streams.err.write(`#${String(issue)} failed: ${String(error)}\n`);
    process.exitCode = 1;
  }
}

function pendingFixes(run: Run, since: string): [number, number][] {
  const history = run.history();
  const pending = mergedIntoIntegration(run.github, since).filter(
    (pullRequest) => !history.onMain(pullRequest.mergeCommit),
  );
  return pending.flatMap((pullRequest) => {
    const messages =
      history.messagesOfMerge(pullRequest.mergeCommit, pullRequest.head) ??
      commitMessages(run.github, pullRequest.number);
    const text = [pullRequest.text, ...messages].join('\n');
    return closingReferences(text).map((issue): [number, number] => [issue, pullRequest.number]);
  });
}

function hasLabel(issue: unknown): boolean {
  return listOf(fieldOf(issue, 'labels')).some((entry) => textAt(entry, 'name') === LABEL);
}

type Tracked = { labelled: boolean; readonly fixedBy: Set<number> };

function addLabel(run: Run, number: number): void {
  const route = repo(run.github, `issues/${String(number)}/labels`);
  call(run.github, route, ['-X', 'POST', '-f', `labels[]=${LABEL}`]);
}

function addComment(run: Run, number: number, pullRequest: number): void {
  const route = repo(run.github, `issues/${String(number)}/comments`);
  call(run.github, route, ['-X', 'POST', '-f', `body=${fixedComment(pullRequest)}`]);
}

type Fix = readonly [issue: number, pullRequest: number];

function labelIssue(run: Run, [number, pullRequest]: Fix, issue: Tracked): void {
  const commented = issue.fixedBy.has(pullRequest);
  if (issue.labelled && commented) {
    return;
  }
  say(run, `#${String(number)}: fixed by #${String(pullRequest)}${dryRunNote(run)}`);
  if (!run.apply) {
    return;
  }
  if (!issue.labelled) {
    addLabel(run, number);
    issue.labelled = true;
  }
  if (!commented) {
    addComment(run, number, pullRequest);
    issue.fixedBy.add(pullRequest);
  }
}

function label(run: Run): void {
  const since = windowStart(mainMergeOpenTimes(run.github), new Date());
  const fixes = pendingFixes(run, since);
  const open = openIssues(run.github);
  const comments = commentsByIssue(run.github, `${since}T00:00:00Z`);
  const tracked = new Map<number, Tracked>(
    [...open].map(([number, issue]) => [
      number,
      {
        labelled: hasLabel(issue),
        fixedBy: new Set(fixingPullRequests(comments.get(number) ?? [])),
      },
    ]),
  );
  for (const fix of fixes) {
    const [number] = fix;
    const issue = tracked.get(number);
    if (issue !== undefined) {
      attempt(run, number, () => {
        labelIssue(run, fix, issue);
      });
    }
  }
}

function mergedOnMain(run: Run): (pullRequest: number) => boolean {
  const history = run.history();
  const commits = new Map(
    mergedIntoIntegration(run.github).map((found) => [found.number, found.mergeCommit]),
  );
  return (pullRequest) => {
    const commit = commits.get(pullRequest) ?? mergeCommitOf(run.github, pullRequest);
    commits.set(pullRequest, commit);
    return history.onMain(commit);
  };
}

function closeIssue(run: Run, number: number): void {
  const route = repo(run.github, `issues/${String(number)}`);
  call(run.github, route, ['-X', 'PATCH', '-f', 'state=closed', '-f', 'state_reason=completed']);
  call(run.github, `${route}/labels/${encodeURIComponent(LABEL)}`, ['-X', 'DELETE']);
}

function close(run: Run): void {
  const labelled = openIssues(run.github, `&labels=${encodeURIComponent(LABEL)}`);
  const comments = commentsByIssue(run.github);
  const onMain = mergedOnMain(run);
  for (const number of labelled.keys()) {
    const fixedBy = fixingPullRequests(comments.get(number) ?? []);
    if (fixedBy.length === 0) {
      say(
        run,
        `#${String(number)}: labelled without a "${COMMENT_PREFIX}N" comment, check by hand`,
      );
      continue;
    }
    attempt(run, number, () => {
      if (!fixedBy.every(onMain)) {
        return;
      }
      say(run, `#${String(number)}: on main through #${fixedBy.join(', #')}${dryRunNote(run)}`);
      if (run.apply) {
        closeIssue(run, number);
      }
    });
  }
}

export function main(
  argv: readonly string[],
  environment: NodeJS.ProcessEnv,
  context: Context,
): void {
  const [mode] = argv;
  const run = {
    github: gitHub(environment['GITHUB_REPOSITORY'] || 'jhonDoe15/nitpicker'),
    apply: argv.includes('--apply'),
    streams: context,
    history: context.history,
  };
  if (mode === 'label') {
    label(run);
  } else if (mode === 'close') {
    close(run);
  } else {
    context.err.write(
      'Usage: node scripts/release/fixed-on-integration/cli.mts label|close [--apply]\n',
    );
    process.exitCode = USAGE_EXIT_CODE;
  }
}
