import type TypeScript from 'typescript';
import { type Layout, readHeadPolicy } from '../../typed/head-policy.mts';
import { policyTestRunner } from '../../../preset/test-runner/policy-runner.mts';
import {
  isUntypedRunnerGlobal,
  missingRunnerTypes,
} from '../../../preset/test-runner/vocabulary/runner-types.mts';
import { isProjectFile, projectFile } from '../../static-checks/shared.mts';

const JAVASCRIPT_FILE = /\.[cm]?jsx?$/u;

export type DiagnosticFilter = {
  readonly layout: Pick<Layout, 'isExcluded' | 'isTestFile' | 'isGeneratedPath' | 'isFixturePath'>;
  readonly contextOnly: ReadonlySet<string>;
  readonly projectRoot: string;
  readonly runner: string;
  readonly untyped: boolean;
};

export function diagnosticFilter(
  contextOnly: ReadonlySet<string>,
  projectRoot: string,
  layout: DiagnosticFilter['layout'],
): DiagnosticFilter {
  const runner = policyTestRunner(readHeadPolicy(), projectRoot);
  const untyped = missingRunnerTypes(runner, projectRoot) !== undefined;
  return { layout, contextOnly, projectRoot, runner, untyped };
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
  const untypedGlobal =
    filter.untyped &&
    filter.layout.isTestFile(file) &&
    isUntypedRunnerGlobal(diagnostic, filter.runner);
  return !(
    filter.layout.isExcluded(file) ||
    filter.layout.isGeneratedPath(file) ||
    (filter.layout.isFixturePath(file) && JAVASCRIPT_FILE.test(file)) ||
    filter.contextOnly.has(file) ||
    untypedGlobal
  );
}
