import { fieldOf, listOf } from '../../../../shared/values/readers.mts';
import {
  type MergedPullRequest,
  commentsByIssue,
  mergedIntoIntegration,
  mergedPullRequest,
  openIssues,
  repo,
  textAt,
  update,
} from '../github.mts';
import { COMMENT_PREFIX, LABEL, fixingPullRequests } from '../issue-text.mts';
import { type Run, attempt, dryRunNote, say, sayDeferred } from '../run/run.mts';

type Lookup = (pullRequest: number) => MergedPullRequest | undefined;

type Closing = { readonly lookup: Lookup; readonly deferred: Set<number>; closed: number };

function pullRequests(run: Run): Lookup {
  const known = new Map<number, MergedPullRequest | undefined>(
    mergedIntoIntegration(run.github).map((found) => [found.number, found]),
  );
  return (number) => {
    if (!known.has(number)) {
      known.set(number, mergedPullRequest(run.github, number));
    }
    return known.get(number);
  };
}

function allOnMain(run: Run, number: number, fixes: readonly (MergedPullRequest | number)[]) {
  const unmerged = fixes.filter((fix) => typeof fix === 'number');
  if (unmerged.length > 0) {
    const names = unmerged.join(', #');
    say(run, `#${String(number)}: names #${names}, not a merged pull request, check by hand`);
    return false;
  }
  const history = run.history();
  return fixes.every((fix) => typeof fix !== 'number' && history.onMain(fix));
}

function closeRequest(run: Run, number: number, issue: unknown): void {
  const labels = listOf(fieldOf(issue, 'labels')).map((entry) => textAt(entry, 'name'));
  update(run.github, repo(run.github, `issues/${String(number)}`), {
    state: 'closed',
    state_reason: 'completed',
    labels: labels.filter((name) => name !== LABEL),
  });
}

function closeIssue(run: Run, [number, issue]: [number, unknown], closing: Closing): boolean {
  if (!run.apply) {
    return true;
  }
  const sent = run.writes.send(() => {
    closeRequest(run, number, issue);
  });
  if (!sent) {
    closing.deferred.add(number);
  }
  return sent;
}

function considerIssue(
  run: Run,
  entry: [number, unknown],
  { fixedBy, closing }: { readonly fixedBy: readonly number[]; readonly closing: Closing },
): void {
  const [number] = entry;
  if (fixedBy.length === 0) {
    say(run, `#${String(number)}: labelled without a "${COMMENT_PREFIX}N" comment, check by hand`);
    return;
  }
  const fixes = fixedBy.map((pullRequest) => closing.lookup(pullRequest) ?? pullRequest);
  if (allOnMain(run, number, fixes) && closeIssue(run, entry, closing)) {
    closing.closed += 1;
    say(run, `#${String(number)}: on main through #${fixedBy.join(', #')}${dryRunNote(run)}`);
  }
}

export function close(run: Run): void {
  const labelled = openIssues(run.github, `&labels=${encodeURIComponent(LABEL)}`);
  const comments = commentsByIssue(run.github);
  const closing: Closing = { lookup: pullRequests(run), deferred: new Set(), closed: 0 };
  for (const entry of labelled) {
    const [number] = entry;
    const fixedBy = fixingPullRequests(comments.get(number) ?? []);
    attempt(run, number, () => {
      considerIssue(run, entry, { fixedBy, closing });
    });
  }
  const done = run.apply ? 'Closed' : 'Would close';
  say(run, `${done} ${String(closing.closed)} of ${String(labelled.size)} labelled issues`);
  sayDeferred(run, closing.deferred);
}
