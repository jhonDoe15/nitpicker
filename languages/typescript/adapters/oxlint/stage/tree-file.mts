import { mkdtemp, rm } from 'node:fs/promises';
import path from 'node:path';
import { runTemporaryFolder } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { seedRepositoryTree } from '../../../../../shared/project-files/project-files.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../../core/tooling/temporary-files.mts';

type SeededStage = {
  readonly stage: string;
  readonly configs: readonly { readonly loadsPlugins: boolean }[];
  readonly treeFile: string;
};

export function stageTreeSeed(
  { stage, configs, treeFile }: SeededStage,
  seed: typeof seedRepositoryTree = seedRepositoryTree,
): Environment {
  return configs.some(({ loadsPlugins }) => loadsPlugins) ? seed(stage, treeFile) : {};
}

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
