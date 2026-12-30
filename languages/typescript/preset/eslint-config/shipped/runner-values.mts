import path from 'node:path';
import {
  mockClearingScopes,
  type MockClearingScope,
} from '../test-honesty/mock-clearing/mock-clearing.mts';
import { setupFilesBesideTestsIn, setupFilesIn } from '../test-honesty/setup-files.mts';
import { stubRestoresIn } from '../test-honesty/stub-restores.mts';
import { codeExtensions } from '../../layout.mts';
import { domTestedProductionFiles } from '../../test-environment/dom-code/dom-code.mts';
import { isDomEnvironment } from '../../test-environment/files/environments.mts';
import { testEnvironmentsFromVariables } from '../../test-environment/test-environment-config.mts';
import type { Environments } from '../../test-environment/typed/environment-types.mts';
import { policyTestRunner } from '../../test-runner/policy-runner.mts';
import { escapedGlob } from '../../test-runner/test-files/test-file-patterns.mts';
import { isReactProject } from '../scope-support.mts';
import type { Shipped } from './policy-values.mts';

const NO_RESTORES = { scope: '.', globals: false, envs: false, concurrent: false };

function testsBelow(root: string): string {
  return path.posix.join(root, `**/*.{test,spec}.${codeExtensions}`);
}

function stubRestores({ root, layout }: Shipped): object[] {
  const everywhere = [...layout.testRoots, ...layout.sourceRoots].map(testsBelow);
  return [NO_RESTORES, ...stubRestoresIn(root)].map(({ scope, globals, envs, concurrent }) => ({
    files: scope === '.' ? everywhere : [testsBelow(scope)],
    globals: !globals,
    envs: !envs,
    concurrent,
  }));
}

function clearedBy(
  { layout }: Shipped,
  scopes: readonly MockClearingScope[],
  clearing: MockClearingScope['clearing'],
): string[][] {
  const folders = scopes
    .filter((each) => each.clearing === clearing)
    .map(({ scope }) => path.posix.join(scope === '.' ? '' : scope, `**/*.${codeExtensions}`));
  return [...layout.testGlobs, ...layout.sourceTestDirectoryGlobs].flatMap((area) =>
    folders.map((folder) => [area, folder]),
  );
}

function testEnvironments({ layout }: Shipped, environments: Environments): object[] {
  const { environment, scopes, aliases = [], setupFiles = [], globalDom } = environments;
  return [{ files: layout.runnableTestGlobs, environment, setupFiles }, ...scopes]
    .filter(({ files }) => files.length > 0)
    .map((scope) => ({
      files: scope.files,
      ignores: 'ignores' in scope ? (scope.ignores ?? []) : [],
      environment: scope.environment ?? null,
      setupFiles: scope.setupFiles ?? [],
      dom: isDomEnvironment(scope.environment),
      aliases,
      globalDom: globalDom ?? null,
    }));
}

/** What the lint policy asks about the project's test runner and its configuration. */
export function usedTestRunnerValues(shipped: Shipped): object {
  const { root, policy, layout, environment } = shipped;
  const runner = policyTestRunner(policy, root);
  const scopes = mockClearingScopes(root);
  const environments = testEnvironmentsFromVariables(environment);
  const isReact = isReactProject({ projectRoot: root, react: policy.react });
  return {
    runner,
    setupFiles: setupFilesIn(root, runner),
    setupFilesBesideTests: setupFilesBesideTestsIn(root, runner),
    stubRestores: stubRestores(shipped),
    restoringTests: clearedBy(shipped, scopes, 'restores'),
    clearingTests: clearedBy(shipped, scopes, 'clears'),
    testEnvironments: testEnvironments(shipped, environments),
    domProduction: isReact
      ? []
      : domTestedProductionFiles(layout, environments, root).map(escapedGlob),
  };
}
