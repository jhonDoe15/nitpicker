import { pathToFileURL } from 'node:url';
import { fieldOf, listOf } from '../../../shared/values/readers.mts';
import {
  type GitHub,
  call,
  comments,
  commitMessages,
  gitHub,
  mainMergeOpenTimes,
  mergedIntoIntegrationSince,
  numberAt,
  onMain,
  pages,
  repo,
  textAt,
} from './github.mts';
import {
  COMMENT_PREFIX,
  LABEL,
  closingReferences,
  fixedComment,
  fixingPullRequests,
  windowStart,
} from './issue-text.mts';

const USAGE_EXIT_CODE = 2;

type Run = { readonly github: GitHub; readonly apply: boolean };

function say(line: string): void {
  process.stdout.write(`${line}\n`);
}

function dryRunNote(run: Run): string {
  return run.apply ? '' : ' (dry run)';
}

function attempt(issue: number, step: () => void): void {
  try {
    step();
  } catch (error) {
    process.stderr.write(`#${String(issue)} failed: ${String(error)}\n`);
    process.exitCode = 1;
  }
}

function pendingFixes(github: GitHub): [number, number][] {
  const since = windowStart(mainMergeOpenTimes(github), new Date());
  const pending = mergedIntoIntegrationSince(github, since).filter(
    (pullRequest) => !onMain(github, pullRequest.number),
  );
  return pending.flatMap((pullRequest) => {
    const text = [pullRequest.text, ...commitMessages(github, pullRequest.number)].join('\n');
    return closingReferences(text).map((issue): [number, number] => [issue, pullRequest.number]);
  });
}

function isOpenIssue(issue: unknown): boolean {
  return fieldOf(issue, 'pull_request') === undefined && textAt(issue, 'state') === 'open';
}

function hasLabel(issue: unknown): boolean {
  return listOf(fieldOf(issue, 'labels')).some((entry) => textAt(entry, 'name') === LABEL);
}

function labelIssue(run: Run, number: number, pullRequest: number): void {
  const route = repo(run.github, `issues/${String(number)}`);
  const issue = call(run.github, route);
  if (!isOpenIssue(issue)) {
    return;
  }
  const labelled = hasLabel(issue);
  const commented = fixingPullRequests(comments(run.github, number)).includes(pullRequest);
  if (labelled && commented) {
    return;
  }
  say(`#${String(number)}: fixed by #${String(pullRequest)}${dryRunNote(run)}`);
  if (run.apply && !labelled) {
    call(run.github, `${route}/labels`, ['-X', 'POST', '-f', `labels[]=${LABEL}`]);
  }
  if (run.apply && !commented) {
    call(run.github, `${route}/comments`, [
      '-X',
      'POST',
      '-f',
      `body=${fixedComment(pullRequest)}`,
    ]);
  }
}

function label(run: Run): void {
  for (const [issue, pullRequest] of pendingFixes(run.github)) {
    attempt(issue, () => {
      labelIssue(run, issue, pullRequest);
    });
  }
}

function closeIssue(run: Run, number: number): void {
  const fixedBy = fixingPullRequests(comments(run.github, number));
  if (fixedBy.length === 0) {
    say(`#${String(number)}: labelled without a "${COMMENT_PREFIX}N" comment, check by hand`);
    return;
  }
  if (!fixedBy.every((pullRequest) => onMain(run.github, pullRequest))) {
    return;
  }
  say(`#${String(number)}: on main through #${fixedBy.join(', #')}${dryRunNote(run)}`);
  if (!run.apply) {
    return;
  }
  const route = repo(run.github, `issues/${String(number)}`);
  call(run.github, route, ['-X', 'PATCH', '-f', 'state=closed', '-f', 'state_reason=completed']);
  call(run.github, `${route}/labels/${encodeURIComponent(LABEL)}`, ['-X', 'DELETE']);
}

function close(run: Run): void {
  const route = repo(run.github, `issues?state=open&labels=${encodeURIComponent(LABEL)}`);
  const labelled = pages(run.github, route).filter(isOpenIssue);
  for (const issue of labelled) {
    const number = numberAt(issue, 'number');
    attempt(number, () => {
      closeIssue(run, number);
    });
  }
}

function main(argv: readonly string[]): void {
  const [mode] = argv;
  const run = {
    github: gitHub(process.env['GITHUB_REPOSITORY'] || 'jhonDoe15/nitpicker'),
    apply: argv.includes('--apply'),
  };
  if (mode === 'label') {
    label(run);
  } else if (mode === 'close') {
    close(run);
  } else {
    process.stderr.write(
      'Usage: node scripts/release/fixed-on-integration/fixed-on-integration.mts label|close [--apply]\n',
    );
    process.exitCode = USAGE_EXIT_CODE;
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  main(process.argv.slice(2));
}
