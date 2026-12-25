import type { ESLint } from 'eslint';
import { fieldsOf } from '../../../../shared/values/readers.mts';
import type {
  Entry,
  ParserOptions,
  PresetLayout,
  PresetPolicy,
  StrictOptions,
} from './typed/eslint-input-types.mts';
import { nitpickerRules as untypedNitpickerRules } from '../eslint-config/registry/policy-plugins.mts';
export { carriedPolicyConfigFor } from '../eslint-config/policies/base.mts';
export { literalGlob } from '../layout/tool-inputs/lint-ignores.mts';
import { strictPresetConfig as untypedStrictPresetConfig } from '../eslint-config/strict.mts';
import { productionLayoutConfigFor as untypedProductionLayoutConfigFor } from '../eslint-config/policy/production-policy.mts';
import { applyRuleExceptions as untypedApplyRuleExceptions } from '../eslint-config/exceptions.mts';
import { logicConfigFor as untypedLogicConfigFor } from '../eslint-config/logic/logic-rules.mts';
import { untypedJavascriptConfig as javascriptWithoutTypesConfig } from '../eslint-config/policy/untyped-javascript.mts';
import {
  scriptRuleEntries as untypedScriptRuleEntries,
  applyJavascriptDialect as dialectApplied,
} from '../../../javascript/preset/eslint-dialect.mts';
import { reactScopeConfigFor as untypedReactScopeConfigFor } from '../eslint-config/react/react-scope.mts';
import { testHonestyConfigFor as untypedTestHonestyConfigFor } from '../eslint-config/test-honesty/index.mts';
import { i18nScopeConfigFor as untypedI18nScopeConfigFor } from '../eslint-config/i18n/i18n-scope.mts';
import {
  serverScopeConfigFor as untypedServerScopeConfigFor,
  booleanCastScopeConfigFor,
  usesBrowserAppTool,
} from '../eslint-config/server/server-scope.mts';
import { nestScopeConfigFor as untypedNestScopeConfigFor } from '../eslint-config/nest/nest-scope.mts';
import { readHeadPolicy as untypedReadHeadPolicy } from '../head-policy.mts';
import { testEnvironmentConfigFor as untypedTestEnvironmentConfigFor } from '../test-environment/test-environment-config.mts';
import type { Environments } from '../test-environment/typed/environment-types.mts';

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
export function readHeadPolicy(): PresetPolicy {
  const policy = untypedReadHeadPolicy();
  return {
    ...policy,
    conventions: policy.conventions ?? {},
    conventionPins: fieldsOf(policy.conventionPins),
  };
}

export { testRunnerLintConfig } from '../eslint-config/runner/runner-lint-config.mts';
export { domProductionConfigFor } from '../test-environment/dom-code/dom-code.mts';
export { fileNameRuleOptions } from '../../conventions/file-name-casing.mts';
export { readableSpacingLevel } from '../../conventions/measures/spacing/blank-lines.mts';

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
