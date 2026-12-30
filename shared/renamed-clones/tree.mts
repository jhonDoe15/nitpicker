import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../processes/run-folder/run-folder.mts';
import { pathInside } from '../filesystem.mts';
import { isGeneratedText } from '../rules/size/unwrappable-lines.mts';
import { readProjectFile } from './files.mts';
import { normalizeSource } from './normalize/normalize.mts';

type TemporaryPaths = {
  readonly track: (filePath: string) => string;
  readonly untrack: (filePath: string) => void;
};

type NormalizedTree = {
  readonly projectRoot: string;
  readonly files: readonly string[];
  readonly syntaxOf: (file: string) => string;
  readonly temporaryPaths: TemporaryPaths;
};

export const RENAMED_SETTINGS = { minTokens: 100, minLines: 5, threshold: 100 };

function writeNormalizedTree({
  projectRoot,
  files,
  syntaxOf,
  directory,
}: Pick<NormalizedTree, 'projectRoot' | 'files' | 'syntaxOf'> & {
  readonly directory: string;
}): void {
  for (const file of files) {
    const text = readProjectFile(projectRoot, file);
    const target = pathInside(directory, file);
    if (text === undefined || target === undefined || isGeneratedText(text)) {
      continue;
    }
    mkdirSync(path.dirname(target), { recursive: true });
    writeFileSync(target, normalizeSource({ text, syntax: syntaxOf(file) }));
  }
}

type Scratch = { readonly tree: string; readonly scratch: string };

export function withScratchTree<Result>(
  temporaryPaths: TemporaryPaths,
  run: (scratch: Scratch) => Result,
): Result {
  const scratch = mkdtempSync(
    path.join(realpathSync.native(runTemporaryFolder()), 'nitpicker-renamed-'),
  );
  temporaryPaths.track(scratch);
  const tree = path.resolve(scratch, 'tree');
  try {
    mkdirSync(tree);
    return run({ tree, scratch });
  } finally {
    rmSync(scratch, { recursive: true, force: true });
    temporaryPaths.untrack(scratch);
  }
}

export function withNormalizedTree<Result>(
  { projectRoot, files, syntaxOf, temporaryPaths }: NormalizedTree,
  run: (scratch: Scratch) => Result,
): Result {
  return withScratchTree(temporaryPaths, ({ tree, scratch }) => {
    writeNormalizedTree({ projectRoot, files, syntaxOf, directory: tree });
    return run({ tree, scratch });
  });
}
