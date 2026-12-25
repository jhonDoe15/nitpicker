import path from 'node:path';
import { notedFacts } from '../../../../../../../shared/engine/model/engine-facts.mts';
import type { NoticeStep } from '../../../../../../../shared/engine/notices/engine-notices.mts';
import { fieldOf, listOf, textOf, textsOf } from '../../../../../../../shared/values/readers.mts';
import { type LoadingLayout, type LoadingProject, projectCode } from './project-code.mts';

export type LoadedPackages = { readonly by: string; readonly packages: readonly string[] };

const STEP: NoticeStep = {
  step: 'dead-code-loaded-packages',
  tool: 'dead-code',
  label: 'knip',
  unchecked: 'The search for packages that code loads by name',
};

export function loadedPackages(
  { projectRoot, environment }: LoadingProject,
  layout: LoadingLayout,
): LoadedPackages[] | undefined {
  const files = projectCode(path.resolve(projectRoot), layout);
  if (files.length === 0) {
    return [];
  }
  const facts = notedFacts(
    { step: STEP, command: ['typescript-loaded-packages'] },
    { projectRoot, files, environment },
  );
  return facts === undefined
    ? undefined
    : listOf(fieldOf(facts, 'loaded')).map((row) => ({
        by: textOf(fieldOf(row, 'by')),
        packages: textsOf(fieldOf(row, 'packages')),
      }));
}
