import { mkdtemp, rm } from 'node:fs/promises';
import path from 'node:path';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { trackTemporaryPath, untrackTemporaryPath } from '../../typed/tooling.mts';

export async function withTreeFile<Result>(
  run: (treeFile: string) => Promise<Result>,
): Promise<Result> {
  const treeRoot = await mkdtemp(path.join(runTemporaryFolder(), 'nitpicker-oxlint-tree-'));
  trackTemporaryPath(treeRoot);
  try {
    return await run(path.join(treeRoot, 'tree.json'));
  } finally {
    await rm(treeRoot, { recursive: true, force: true });
    untrackTemporaryPath(treeRoot);
  }
}
