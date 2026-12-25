import path from 'node:path';
import { notedFacts } from '../../../../../../../shared/engine/model/engine-facts.mts';
import type { NoticeStep } from '../../../../../../../shared/engine/notices/engine-notices.mts';
import { fieldOf, listOf, textOf, textsOf } from '../../../../../../../shared/values/readers.mts';
import { globOfPath } from '../siblings/glob-of-path.mts';
import { type LoadingLayout, type LoadingProject, projectCode } from './project-code.mts';

export type LoadedFolder = { readonly by: string; readonly entries: readonly string[] };

const STEP: NoticeStep = {
  step: 'dead-code-loaded-folders',
  tool: 'dead-code',
  label: 'knip',
  unchecked: 'The search for folders that code loads at run time',
};

export function loadedFolders(
  { projectRoot, environment }: LoadingProject,
  layout: LoadingLayout,
): LoadedFolder[] {
  const files = projectCode(path.resolve(projectRoot), layout).filter(
    (file) => !layout.isTestFile(file),
  );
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
