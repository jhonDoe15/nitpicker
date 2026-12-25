import { fieldOf, listOf } from '../../../../shared/values/readers.mts';
import {
  type MergedPullRequest,
  call,
  commentsByIssue,
  mergedIntoIntegration,
  mergedPullRequest,
  openIssues,
  repo,
  textAt,
  update,
} from '../github.mts';
import { COMMENT_PREFIX, LABEL, fixingPullRequests } from '../issue-text.mts';
import { type Fix, pendingFixes } from '../pending/pending.mts';
import { type Run, attempt, dryRunNote, say, sayDeferred } from '../run/run.mts';

type Lookup = (pullRequest: number) => MergedPullRequest | undefined;

type Closing = {
  readonly lookup: Lookup;
  readonly waiting: ReadonlyMap<number, readonly number[]>;
  readonly deferred: Set<number>;
  closed: number;
};

function lookupIn(run: Run, merged: readonly MergedPullRequest[]): Lookup {
  const known = new Map<number, MergedPullRequest | undefined>(
    merged.map((found) => [found.number, found]),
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

function waitingFixes(fixes: readonly Fix[]): Map<number, number[]> {
  const waiting = new Map<number, number[]>();
  for (const [issue, pullRequest] of fixes) {
    const group = waiting.get(issue);
    if (group) {
      group.push(pullRequest);
    } else {
      waiting.set(issue, [pullRequest]);
    }
  }
  return waiting;
}

function closeRequest(run: Run, number: number): boolean {
  const route = repo(run.github, `issues/${String(number)}`);
  const issue = call(run.github, route);
  const labels = listOf(fieldOf(issue, 'labels')).map((entry) => textAt(entry, 'name'));
  if (textAt(issue, 'state') !== 'open' || !labels.includes(LABEL)) {
    return false;
  }
  update(run.github, route, {
    state: 'closed',
    state_reason: 'completed',
    labels: labels.filter((name) => name !== LABEL),
  });
  return true;
}

function closeIssue(run: Run, number: number, closing: Closing): boolean {
  if (!run.apply) {
    return true;
  }
  let closed = false;
  const sent = run.writes.send(() => {
    closed = closeRequest(run, number);
  });
  if (!sent) {
    closing.deferred.add(number);
  }
  return closed;
}

function waitsForMain(run: Run, number: number, closing: Closing): boolean {
  const later = closing.waiting.get(number) ?? [];
  if (later.length > 0) {
    say(run, `#${String(number)}: stays open for #${later.join(', #')}, not on main yet`);
  }
  return later.length > 0;
}

function considerIssue(
  run: Run,
  number: number,
  { fixedBy, closing }: { readonly fixedBy: readonly number[]; readonly closing: Closing },
): void {
  if (fixedBy.length === 0) {
    say(run, `#${String(number)}: labelled without a "${COMMENT_PREFIX}N" comment, check by hand`);
    return;
  }
  const fixes = fixedBy.map((pullRequest) => closing.lookup(pullRequest) ?? pullRequest);
  const ready = allOnMain(run, number, fixes) && !waitsForMain(run, number, closing);
  if (ready && closeIssue(run, number, closing)) {
    closing.closed += 1;
    say(run, `#${String(number)}: on main through #${fixedBy.join(', #')}${dryRunNote(run)}`);
  }
}

function closeLabelled(run: Run, labelled: readonly number[]): void {
  const comments = commentsByIssue(run.github);
  const merged = mergedIntoIntegration(run.github);
  const closing: Closing = {
    lookup: lookupIn(run, merged),
    waiting: waitingFixes(pendingFixes(run, merged)),
    deferred: new Set(),
    closed: 0,
  };
  for (const number of labelled) {
    const fixedBy = fixingPullRequests(comments.get(number) ?? []);
    attempt(run, number, () => {
      considerIssue(run, number, { fixedBy, closing });
    });
  }
  const done = run.apply ? 'Closed' : 'Would close';
  say(run, `${done} ${String(closing.closed)} of ${String(labelled.length)} labelled issues`);
  sayDeferred(run, closing.deferred);
}

export function close(run: Run): void {
  const labelled = openIssues(run.github, `&labels=${encodeURIComponent(LABEL)}`);
  if (labelled.size > 0) {
    closeLabelled(run, [...labelled.keys()]);
  }
}
