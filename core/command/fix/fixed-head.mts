import type { FixOutcome } from '../../fix/typed/fix-types.mts';
import type { SharedWorktree } from '../../diff/comparison/snapshots/run-types.mts';

type HeadOfRun = {
  readonly captureHead: unknown;
  readonly sharedHeadWorktree?: SharedWorktree | undefined;
};

export function headAfterFixes(
  { captureHead, sharedHeadWorktree }: HeadOfRun,
  { fixedFiles, fixedFindings = [], toolErrors, dryRun }: FixOutcome,
): HeadOfRun {
  const mayHaveChanged =
    dryRun === undefined &&
    [fixedFiles, fixedFindings, toolErrors].some((results) => results.length > 0);
  return sharedHeadWorktree !== undefined && mayHaveChanged
    ? { captureHead: undefined, sharedHeadWorktree: undefined }
    : { captureHead, sharedHeadWorktree };
}
