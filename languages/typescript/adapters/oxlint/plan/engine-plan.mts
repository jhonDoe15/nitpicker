import { Readable } from 'node:stream';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { runEngine } from '../../../../../shared/engine/engine-run.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import { parseJson, textsOf } from '../../../../../shared/values/readers.mts';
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
const ENGINE_MESSAGE = /^nitpicker-engine: (?<message>.*)\n$/su;

async function answered(environment: Environment, request: object, config = ''): Promise<unknown> {
  const run = await runEngine([COMMAND], {
    binary: findEngine(environment),
    input: Readable.from([`${JSON.stringify(request)}\n${config}`]),
  });
  if (run.status !== 0) {
    throw new Error(run.stderr.replace(ENGINE_MESSAGE, '$<message>'));
  }
  return parseJson(run.stdout);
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

/** What a config, given as `ConfigData` writes it, says about files of the root. */
export async function configPlan(
  { root, environment }: Asked,
  files: readonly string[],
  config: string,
): Promise<ConfigPlan> {
  const plan = await answered(environment, { root, files }, config);
  if (!isConfigPlan(plan)) {
    throw new TypeError(`The engine did not answer ${COMMAND} with a plan`);
  }
  return plan;
}
