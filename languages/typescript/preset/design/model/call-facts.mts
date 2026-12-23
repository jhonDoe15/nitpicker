import { unusedResults } from '../../../../../shared/engine/model/call-facts.mts';
import { fieldOf, textOf } from '../../../../../shared/values/readers.mts';
import { projectFilePaths } from '../../../../../shared/project-files/project-files.mts';
import { globMatcher } from '../../unused-api/test-only/typed/layout-views.mts';
import type { PackagesInfo } from '../../unused-api/workspace/workspace-types.mts';
import type { DesignFacts } from '../design-types.mts';
import type { DesignLayout, Frameworks } from '../typed/views.mts';
import { modelPackages } from './model-facts.mts';

type Request = {
  readonly projectRoot: string;
  readonly packagesInfo: PackagesInfo;
  readonly layout: DesignLayout;
  readonly frameworks: Frameworks | undefined;
  readonly environment: NodeJS.ProcessEnv;
};

const SOURCE = /(?<!\.d)\.(?:[cm]?[jt]s|[jt]sx)$/u;

export function withUnusedResults(facts: DesignFacts, request: Request): DesignFacts {
  const { projectRoot, layout, frameworks, environment } = request;
  const files = projectFilePaths(projectRoot).filter((file) => SOURCE.test(file));
  const called = [...(layout.entryPoints ?? []), ...(frameworks?.defaultExports ?? [])].map(
    (glob) => globMatcher(glob),
  );
  const judged = new Set(facts.modules.map(({ file }) => file));
  const unused = unusedResults({
    projectRoot,
    environment,
    files,
    tests: files.filter((file) => layout.isTestPath(file) || layout.isTestFile(file)),
    entries: files.filter((file) => called.some((matcher) => matcher.test(file))),
    packages: modelPackages(files, request),
  }).filter((row) => judged.has(textOf(fieldOf(row, 'file'))));
  return { ...facts, unused };
}
