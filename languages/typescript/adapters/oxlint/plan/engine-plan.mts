import type { Environment } from '../../../../../shared/processes/environment.mts';
import { textsOf } from '../../../../../shared/values/readers.mts';
import { engineAnswer } from '../../../preset/eslint-config/shipped/engine-question.mts';
import { hasFields } from '../../../preset/eslint-config/runner/node-test-plugin.mts';
import type { PlanGroup, RuleMessages } from './oxlint-shapes.mts';

type Asked = { readonly root: string; readonly environment: Environment };

/** Which files a lint config is about and what is on for them, in groups of files with the same rules. */
export type ConfigPlan = {
  readonly groups: readonly PlanGroup[];
  readonly noInlineConfig: readonly string[];
  readonly typedPluginRules: readonly string[];
  readonly ruleMessages: RuleMessages;
};

const COMMAND = 'typescript-lint-plan';
function answered(environment: Environment, about: object, told?: string): Promise<unknown> {
  return engineAnswer(environment, {
    command: COMMAND,
    about,
    ...(told === undefined ? {} : { told }),
  });
}

function isConfigPlan(value: unknown): value is ConfigPlan {
  return hasFields(value, ['groups', 'noInlineConfig', 'typedPluginRules', 'ruleMessages']);
}

/** The files the globs name, sorted. */
export async function lintedFiles(
  { root, environment }: Asked,
  patterns: readonly string[],
): Promise<string[]> {
  return textsOf(await answered(environment, { root, patterns }));
}

function planOf(answer: unknown): ConfigPlan {
  if (!isConfigPlan(answer)) {
    throw new TypeError(`The engine did not answer ${COMMAND} with a plan`);
  }
  return answer;
}

/** What nitpicker's own policy, given what `policyRequest` tells about the project, says about the globs' files. */
export async function shippedPlan(
  { root, environment }: Asked,
  patterns: readonly string[],
  project: string,
): Promise<ConfigPlan> {
  return planOf(await answered(environment, { root, patterns, shipped: true }, project));
}

/** The rules of nitpicker's coding standards for these files, given what `standardsRequest` tells about the project. */
export async function standardsPlan(
  { root, environment }: Asked,
  files: readonly string[],
  project: string,
): Promise<ConfigPlan> {
  return planOf(await answered(environment, { root, files, shipped: true }, project));
}

/** What a config, given as `ConfigData` writes it, says about files of the root. */
export async function configPlan(
  { root, environment }: Asked,
  files: readonly string[],
  config: string,
): Promise<ConfigPlan> {
  return planOf(await answered(environment, { root, files }, config));
}
