import { fieldOf, listOf } from '../../../shared/values/readers.mts';
import { close } from './close/close.mts';
import {
  call,
  commentsByIssue,
  commitMessages,
  gitHub,
  mainMergeOpenTimes,
  mergedIntoIntegration,
  openIssues,
  repo,
  textAt,
} from './github.mts';
import type { History } from './history/history.mts';
import {
  LABEL,
  closingReferences,
  fixedComment,
  fixingPullRequests,
  windowStart,
} from './issue-text.mts';
import { type Run, type Streams, attempt, dryRunNote, say, sayDeferred } from './run/run.mts';
import { pacedWrites } from './writes/writes.mts';

const USAGE_EXIT_CODE = 2;

type Context = Streams & {
  readonly history: () => History;
  readonly pause: (milliseconds: number) => void;
};

function pendingFixes(run: Run, since: string): [number, number][] {
  const history = run.history();
  const pending = mergedIntoIntegration(run.github, since).filter(
    (pullRequest) => !history.onMain(pullRequest),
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

function writeLabel(run: Run, number: number, issue: Tracked): boolean {
  if (issue.labelled) {
    return true;
  }
  issue.labelled = run.writes.send(() => {
    addLabel(run, number);
  });
  return issue.labelled;
}

function writeComment(run: Run, [number, pullRequest]: Fix, issue: Tracked): boolean {
  if (issue.fixedBy.has(pullRequest)) {
    return true;
  }
  const sent = run.writes.send(() => {
    addComment(run, number, pullRequest);
  });
  if (sent) {
    issue.fixedBy.add(pullRequest);
  }
  return sent;
}

function labelIssue(run: Run, fix: Fix, issue: Tracked): boolean {
  const [number, pullRequest] = fix;
  if (issue.labelled && issue.fixedBy.has(pullRequest)) {
    return true;
  }
  if (run.apply && !(writeLabel(run, number, issue) && writeComment(run, fix, issue))) {
    return false;
  }
  say(run, `#${String(number)}: fixed by #${String(pullRequest)}${dryRunNote(run)}`);
  return true;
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
  const deferred = new Set<number>();
  for (const fix of fixes) {
    const [number] = fix;
    const issue = tracked.get(number);
    if (issue !== undefined) {
      attempt(run, number, () => {
        if (!labelIssue(run, fix, issue)) {
          deferred.add(number);
        }
      });
    }
  }
  sayDeferred(run, deferred);
}

function once(history: () => History): () => History {
  let read: History | undefined;
  return () => {
    read ??= history();
    return read;
  };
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
    history: once(context.history),
    writes: pacedWrites(context.pause),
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
