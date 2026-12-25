import path from 'node:path';
import { notedFacts } from '../../../../../../../shared/engine/model/engine-facts.mts';
import type { NoticeStep } from '../../../../../../../shared/engine/notices/engine-notices.mts';
import { globsMatcher } from '../../../../../../../shared/paths/glob.mts';
import { CODE_FILE } from '../../../../../../../shared/patterns/file-patterns.mts';
import type { Environment } from '../../../../../../../shared/processes/environment.mts';
import { fieldOf, listOf, textOf, textsOf } from '../../../../../../../shared/values/readers.mts';
import type { Layout } from '../../../../typed/head-policy.mts';
import { projectFilesUnder } from '../../typed/entry-views.mts';
import { globOfPath } from '../siblings/glob-of-path.mts';

export type LoadedFolder = { readonly by: string; readonly entries: readonly string[] };

type LoadingLayout = Pick<
  Layout,
  'isTestFile' | 'isExcluded' | 'isGeneratedPath' | 'excludedGlobs'
>;

const SKIPPED = new Set(['node_modules', '.git']);
const STEP: NoticeStep = {
  step: 'dead-code-loaded-folders',
  tool: 'dead-code',
  label: 'knip',
  unchecked: 'The search for folders that code loads at run time',
};

function productionFiles(projectRoot: string, layout: LoadingLayout): string[] {
  const isExcluded = globsMatcher(layout.excludedGlobs);
  return projectFilesUnder(projectRoot, {
    includeIgnored: false,
    skipDirectory: (_absolute, entry) => SKIPPED.has(entry.name),
  })
    .map((file) => path.relative(projectRoot, file).split(path.sep).join('/'))
    .filter(
      (file) =>
        CODE_FILE.test(file) &&
        !layout.isTestFile(file) &&
        !layout.isExcluded(file) &&
        !layout.isGeneratedPath(file) &&
        !isExcluded(file),
    );
}

export function loadedFolders(
  { projectRoot, environment }: { readonly projectRoot: string; readonly environment: Environment },
  layout: LoadingLayout,
): LoadedFolder[] {
  const files = productionFiles(path.resolve(projectRoot), layout);
  if (files.length === 0) {
    return [];
  }
  const facts = notedFacts(
    { step: STEP, command: ['typescript-loaded-folders'] },
    { projectRoot, files, environment },
  );
  return listOf(fieldOf(facts, 'loaded')).map((folder) => ({
    by: textOf(fieldOf(folder, 'by')),
    entries: textsOf(fieldOf(folder, 'files')).map((file) => globOfPath(file)),
  }));
}
