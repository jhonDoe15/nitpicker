import { type MergedPullRequest, commitMessages } from '../github.mts';
import { closingReferences } from '../issue-text.mts';
import type { Run } from '../run/run.mts';

export type Fix = readonly [issue: number, pullRequest: number];

export function pendingFixes(run: Run, merged: readonly MergedPullRequest[]): Fix[] {
  const history = run.history();
  const pending = merged.filter((pullRequest) => !history.onMain(pullRequest));
  return pending.flatMap((pullRequest) => {
    const messages =
      history.messagesOfMerge(pullRequest.mergeCommit, pullRequest.head) ??
      commitMessages(run.github, pullRequest.number);
    const text = [pullRequest.text, ...messages].join('\n');
    return closingReferences(text).map((issue): Fix => [issue, pullRequest.number]);
  });
}
