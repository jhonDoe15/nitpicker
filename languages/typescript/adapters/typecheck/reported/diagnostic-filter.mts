import type TypeScript from 'typescript';
import type { Layout } from '../../typed/head-policy.mts';
import { isProjectFile, projectFile } from '../../static-checks/project-files/project-file.mts';
import { JAVASCRIPT_FILE } from '../../../../../shared/patterns/file-patterns.mts';

export type DiagnosticFilter = {
  readonly layout: Pick<Layout, 'isExcluded' | 'isTestFile' | 'isGeneratedPath' | 'isFixturePath'>;
  readonly contextOnly: ReadonlySet<string>;
  readonly projectRoot: string;
  readonly isUntypedGlobal: (diagnostic: TypeScript.Diagnostic) => boolean;
};

function isLeftOut(file: string, filter: DiagnosticFilter): boolean {
  const { layout } = filter;
  return (
    layout.isExcluded(file) ||
    layout.isGeneratedPath(file) ||
    (layout.isFixturePath(file) && JAVASCRIPT_FILE.test(file)) ||
    filter.contextOnly.has(file)
  );
}

export function isReportedDiagnostic(
  diagnostic: TypeScript.Diagnostic,
  filter: DiagnosticFilter,
): boolean {
  if (diagnostic.file === undefined) {
    return true;
  }
  if (!isProjectFile(filter.projectRoot, diagnostic.file.fileName)) {
    return false;
  }
  const file = projectFile(filter.projectRoot, diagnostic.file.fileName);
  const untypedGlobal = filter.layout.isTestFile(file) && filter.isUntypedGlobal(diagnostic);
  return !(isLeftOut(file, filter) || untypedGlobal);
}
