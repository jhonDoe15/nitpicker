import { RUN_WORKING_TREE_VARIABLE, outputFolders, runWorkingTreeValue } from './run-stamp.mts';

type Shared = { readonly root: string; readonly outputRoot: string };

/** What the environment of a process of the run names the working tree with: nothing when it has no digest. */
export type RunWorkingTree = Readonly<Record<string, string>>;

function restored(previous: string | undefined): void {
  if (previous === undefined) {
    Reflect.deleteProperty(process.env, RUN_WORKING_TREE_VARIABLE);
  } else {
    process.env[RUN_WORKING_TREE_VARIABLE] = previous;
  }
}

async function restoredWhenSettled<Result>(
  pending: Promise<Result>,
  restore: () => void,
): Promise<Result> {
  try {
    return await pending;
  } finally {
    restore();
  }
}

export function withRunWorkingTree<Result>(
  { root, outputRoot }: Shared,
  projectRoots: readonly string[],
  run: (workingTree: RunWorkingTree) => Result | Promise<Result>,
): Result | Promise<Result> {
  const folders = [root, ...projectRoots].flatMap((folder) => outputFolders(folder, outputRoot));
  const shared = runWorkingTreeValue(root, folders);
  if (shared.kind !== 'digest') {
    return run({});
  }
  const previous = process.env[RUN_WORKING_TREE_VARIABLE];
  process.env[RUN_WORKING_TREE_VARIABLE] = shared.value;
  function restore(): void {
    restored(previous);
  }
  try {
    const result = run({ [RUN_WORKING_TREE_VARIABLE]: shared.value });
    if (result instanceof Promise) {
      return restoredWhenSettled(result, restore);
    }
    restore();
    return result;
  } catch (error) {
    restore();
    throw error;
  }
}
