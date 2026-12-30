import path from 'node:path';
import { seedUnlistedTree } from '../../../../../shared/project-files/project-files.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { inTemporaryFolder } from '../../../../../core/tooling/temporary-files.mts';

type SeededStage = {
  readonly stage: string;
  readonly configs: readonly { readonly loadsPlugins: boolean }[];
  readonly treeFile: string;
};

export function stageTreeSeed(
  { stage, configs, treeFile }: SeededStage,
  seed: typeof seedUnlistedTree = seedUnlistedTree,
): Environment {
  return configs.some(({ loadsPlugins }) => loadsPlugins) ? seed(stage, treeFile) : {};
}

export async function withTreeFile<Result>(
  run: (treeFile: string) => Promise<Result>,
): Promise<Result> {
  return await inTemporaryFolder('nitpicker-oxlint-tree-', (folder) =>
    run(path.join(folder, 'tree.json')),
  );
}
