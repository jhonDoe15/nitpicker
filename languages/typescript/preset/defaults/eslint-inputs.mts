import type { ESLint } from 'eslint';
import { fieldsOf } from '../../../../shared/values/readers.mts';
import type {
  Entry,
  ParserOptions,
  PresetLayout,
  PresetPolicy,
  SecurityFacts,
  StrictOptions,
} from './typed/eslint-input-types.mts';
import { errorWrappingPolicy as untypedErrorWrappingPolicy } from '../eslint-config/policies/error-wrapping-policy.mts';
import { nitpickerRules as untypedNitpickerRules } from '../eslint-config/registry/policy-plugins.mts';
export { carriedPolicyConfigFor } from '../eslint-config/policies/base.mts';
export { literalGlob } from '../layout/tool-inputs/lint-ignores.mts';
import { strictPresetConfig as untypedStrictPresetConfig } from '../eslint-config/strict.mts';
import {
  UNUSED_PARAMETERS as untypedUnusedParameters,
  usesRouteHandlerFramework as untypedUsesRouteHandlerFramework,
  productionLayoutConfigFor as untypedProductionLayoutConfigFor,
} from '../eslint-config/policy/production-policy.mts';
import { applyRuleExceptions as untypedApplyRuleExceptions } from '../eslint-config/exceptions.mts';
import { logicConfigFor as untypedLogicConfigFor } from '../eslint-config/logic/logic-rules.mts';
import { untypedJavascriptConfig as javascriptWithoutTypesConfig } from '../eslint-config/policy/untyped-javascript.mts';
import { scriptRuleEntries as untypedScriptRuleEntries } from '../../../javascript/preset/eslint-dialect.mts';
import { applyJavascriptDialect as dialectApplied } from '../eslint-config/typed/policy-views.mts';
import {
  reactRuleIds as untypedReactRuleIds,
  reactTestRuleIds as untypedReactTestRuleIds,
} from '../eslint-config/react/react-rules.mts';
import {
  analyzedProjectRoot as untypedAnalyzedProjectRoot,
  isReactProject as untypedIsReactProject,
  reactScopeConfigFor as untypedReactScopeConfigFor,
} from '../eslint-config/react/react-scope.mts';
import { testHonestyConfigFor as untypedTestHonestyConfigFor } from '../eslint-config/test-honesty/index.mts';
import {
  setupFilesBesideTestsIn as untypedSetupFilesBesideTestsIn,
  setupFilesIn as untypedSetupFilesIn,
} from '../eslint-config/test-honesty/setup-files.mts';
import { stubRestoresIn as untypedStubRestoresIn } from '../eslint-config/test-honesty/stub-restores.mts';
import { mockClearingScopes as untypedMockClearingScopes } from '../eslint-config/test-honesty/mock-clearing/mock-clearing.mts';
import { readDependencyNames as untypedReadDependencyNames } from '../eslint-config/scope-support.mts';
import { securityFactsFor as untypedSecurityFactsFor } from '../eslint-config/policy/security-facts.mts';
import { i18nRuleIds as untypedI18nRuleIds } from '../eslint-config/i18n/i18n-rules.mts';
import {
  i18nScopeConfigFor as untypedI18nScopeConfigFor,
  isI18nProject as untypedIsI18nProject,
} from '../eslint-config/i18n/i18n-scope.mts';
import {
  isServerProject as untypedIsServerProject,
  serverScopeConfigFor as untypedServerScopeConfigFor,
  booleanCastScopeConfigFor,
  usesBrowserAppTool,
} from '../eslint-config/server/server-scope.mts';
import { serverRuleIds as untypedServerRuleIds } from '../eslint-config/server/server-rules.mts';
import { isNestProject as untypedIsNestProject } from '../eslint-config/nest/nest-project.mts';
import { nestScopeConfigFor as untypedNestScopeConfigFor } from '../eslint-config/nest/nest-scope.mts';
import {
  readHeadPolicy as untypedReadHeadPolicy,
  readLayout as untypedReadLayout,
} from '../head-policy.mts';
import { precedenceLayers as untypedPrecedenceLayers } from '../../../../shared/conventions/tool-precedence.mts';
import { existingRoots as untypedExistingRoots } from '../layout.mts';
import { assertionFunctionNames as untypedAssertionFunctionNames } from '../../conventions/measures/assertion-functions.mts';
import { typeImportFixStyle as untypedTypeImportFixStyle } from '../../conventions/type-import-style.mts';
import { detachedWorkRunnerNames as untypedDetachedWorkRunnerNames } from '../../conventions/measures/detached-work-runners.mts';
import { routeAuthEntries as untypedRouteAuthEntries } from '../../conventions/measures/routes/route-auth.mts';
import { softDeleteFilterEntries as untypedSoftDeleteFilterEntries } from '../../conventions/measures/database/soft-delete-filters.mts';
import { projectOpensTransactions as untypedProjectOpensTransactions } from '../../conventions/measures/database/transactions.mts';
import { ormsOf as untypedOrmsOf } from '../eslint-plugin/rules/support/orm/orms.mts';
import {
  testEnvironmentConfigFor as untypedTestEnvironmentConfigFor,
  testEnvironmentsFromVariables as untypedTestEnvironmentsFromVariables,
} from '../test-environment/test-environment-config.mts';
import type { Environments } from '../test-environment/typed/environment-types.mts';
import { withRunnerTestPaths as untypedWithRunnerTestPaths } from '../test-runner/test-files/test-file-patterns.mts';
import { policyTestRunner as untypedPolicyTestRunner } from '../test-runner/policy-runner.mts';

type Conventions = PresetPolicy['conventions'];

export type { Entry, ParserOptions, PresetLayout, PresetPolicy, StrictOptions };

type Plugin = ESLint.Plugin;

type TestEnvironments = Environments;

function isEntries(value: unknown): value is Entry[] {
  return Array.isArray(value);
}

export function entriesOf(value: unknown): Entry[] {
  if (!isEntries(value)) {
    throw new TypeError('ESLint policy entries must be an array');
  }
  return value;
}

function isPlugin(value: unknown): value is Plugin {
  return typeof value === 'object' && value !== null && 'rules' in value;
}

export function pluginOf(value: unknown): Plugin {
  if (!isPlugin(value)) {
    throw new TypeError('The nitpicker ESLint plugin does not load');
  }
  return value;
}

export const nitpickerRules: Plugin = pluginOf(untypedNitpickerRules);
export const errorWrappingPolicy: unknown = untypedErrorWrappingPolicy;
export const UNUSED_PARAMETERS: unknown = untypedUnusedParameters;
export function readHeadPolicy(): PresetPolicy {
  const policy = untypedReadHeadPolicy();
  return {
    ...policy,
    conventions: policy.conventions ?? {},
    conventionPins: fieldsOf(policy.conventionPins),
  };
}
export const readLayout: () => PresetLayout = untypedReadLayout;
export const reactRuleIds: readonly string[] = untypedReactRuleIds;
export const reactTestRuleIds: readonly string[] = untypedReactTestRuleIds;
export const i18nRuleIds: readonly string[] = untypedI18nRuleIds;
export const serverRuleIds: readonly string[] = untypedServerRuleIds;
export const analyzedProjectRoot: () => string = untypedAnalyzedProjectRoot;
export const usesRouteHandlerFramework: (dependencyNames: readonly string[]) => boolean =
  untypedUsesRouteHandlerFramework;
export const readDependencyNames: (projectRoot: string) => string[] = untypedReadDependencyNames;
export const isReactProject: (options: {
  readonly projectRoot: string;
  readonly react: Readonly<Record<string, unknown>>;
}) => boolean = untypedIsReactProject;
export const isI18nProject: (options: {
  readonly projectRoot: string;
  readonly i18n: Readonly<Record<string, unknown>>;
  readonly javascript: boolean;
}) => boolean = untypedIsI18nProject;
export const isServerProject: (projectRoot: string) => boolean = untypedIsServerProject;
export const isNestProject: (projectRoot: string) => boolean = untypedIsNestProject;
export const securityFactsFor: (
  projectRoot: string,
  isProductionFile: (file: string) => boolean,
) => SecurityFacts = untypedSecurityFactsFor;
export const setupFilesIn: (projectRoot: string, runner: string) => string[] = untypedSetupFilesIn;
export const setupFilesBesideTestsIn: (projectRoot: string, runner: string) => string[] =
  untypedSetupFilesBesideTestsIn;
export const policyTestRunner: (policy: PresetPolicy, projectRoot: string) => string =
  untypedPolicyTestRunner;
export const withRunnerTestPaths: (layout: PresetLayout, projectRoot: string) => PresetLayout =
  untypedWithRunnerTestPaths;

export { testRunnerLintConfig } from '../eslint-config/runner/runner-lint-config.mts';
export { domProductionConfigFor } from '../test-environment/dom-code/dom-code.mts';
export const stubRestoresIn: (projectRoot: string) => unknown[] = untypedStubRestoresIn;
export const mockClearingScopes: (projectRoot: string) => unknown[] = untypedMockClearingScopes;
export const existingRoots: (projectRoot: string, roots: readonly string[]) => string[] =
  untypedExistingRoots;
export const testEnvironmentsFromVariables: (variables: NodeJS.ProcessEnv) => TestEnvironments =
  untypedTestEnvironmentsFromVariables;
export { fileNameRuleOptions } from '../../conventions/file-name-casing.mts';
export { readableSpacingLevel } from '../../conventions/measures/spacing/blank-lines.mts';
export const typeImportFixStyle: (conventions: Conventions) => unknown = untypedTypeImportFixStyle;
export const assertionFunctionNames: (conventions: Conventions) => string[] =
  untypedAssertionFunctionNames;
export const detachedWorkRunnerNames: (conventions: Conventions) => string[] =
  untypedDetachedWorkRunnerNames;
export const routeAuthEntries: (conventions: Conventions) => string[] = untypedRouteAuthEntries;
export const softDeleteFilterEntries: (conventions: Conventions) => string[] =
  untypedSoftDeleteFilterEntries;
export const projectOpensTransactions: (conventions: Conventions) => boolean =
  untypedProjectOpensTransactions;
export const ormsOf: (dependencies: readonly string[]) => string[] = untypedOrmsOf;
export const precedenceLayers: (precedence: string[] | undefined) => {
  readonly usesProject: boolean;
} = untypedPrecedenceLayers;

export function strictPresetConfig(
  layout: PresetLayout,
  parserOptions: ParserOptions,
  options: StrictOptions,
): Entry[] {
  return entriesOf(
    Reflect.apply(untypedStrictPresetConfig, undefined, [layout, parserOptions, options]),
  );
}

export function productionLayoutConfigFor(
  layout: PresetLayout,
  options: { readonly react: boolean },
): Entry[] {
  return entriesOf(untypedProductionLayoutConfigFor(layout, options));
}

export function logicConfigFor(files: readonly string[], parserOptions: ParserOptions): Entry[] {
  return entriesOf(untypedLogicConfigFor([...files], parserOptions));
}

export function untypedJavascriptConfig(options: {
  readonly tsconfigFile: string;
  readonly projectRoot: string;
  readonly layout: PresetLayout;
}): Entry[] {
  return entriesOf(Reflect.apply(javascriptWithoutTypesConfig, undefined, [options]));
}

export async function reactScopeConfigFor(
  layout: PresetLayout,
  react: Readonly<Record<string, unknown>>,
): Promise<Entry[]> {
  const entries: unknown = await Reflect.apply(untypedReactScopeConfigFor, undefined, [
    layout,
    react,
  ]);
  return entriesOf(entries);
}

export async function i18nScopeConfigFor(
  layout: PresetLayout,
  i18n: Readonly<Record<string, unknown>>,
): Promise<Entry[]> {
  const entries: unknown = await Reflect.apply(untypedI18nScopeConfigFor, undefined, [
    layout,
    i18n,
  ]);
  return entriesOf(entries);
}

export function serverScopeConfigFor(
  layout: PresetLayout,
  options: { readonly browser: boolean },
): Entry[] {
  return entriesOf(Reflect.apply(untypedServerScopeConfigFor, undefined, [layout, options]));
}

export { booleanCastScopeConfigFor, usesBrowserAppTool };

export function nestScopeConfigFor(files: readonly string[]): Entry[] {
  return entriesOf(untypedNestScopeConfigFor([...files]));
}

export function testHonestyConfigFor(
  layout: PresetLayout,
  options: {
    readonly runner: string;
    readonly assertionFunctionNames: readonly string[];
    readonly setupFiles: readonly string[];
    readonly setupFilesBesideTests: readonly string[];
    readonly stubRestores: readonly unknown[];
    readonly mockClearingScopes: readonly unknown[];
    readonly testRootsOnDisk: readonly string[];
  },
): Entry[] {
  return entriesOf(Reflect.apply(untypedTestHonestyConfigFor, undefined, [layout, options]));
}

export function testEnvironmentConfigFor(
  layout: PresetLayout,
  environments: TestEnvironments,
  runner: string,
): Entry[] {
  return entriesOf(
    Reflect.apply(untypedTestEnvironmentConfigFor, undefined, [layout, environments, runner]),
  );
}

export function applyJavascriptDialect(entries: Entry[], policy: PresetPolicy): Entry[] {
  return entriesOf(dialectApplied(entries, policy));
}

export function scriptRuleEntries(files: readonly string[]): Entry[] {
  return entriesOf(untypedScriptRuleEntries(files));
}

export function applyRuleExceptions(
  entries: Entry[],
  exceptions: PresetPolicy['exceptions'],
  options: { readonly projectRules: boolean },
): Entry[] {
  return entriesOf(
    untypedApplyRuleExceptions(
      entries,
      exceptions,
      options.projectRules ? { projectRules: true } : {},
    ),
  );
}
