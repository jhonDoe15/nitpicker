import { builtinModules } from 'node:module';
import {
  type Environment,
  requiredSwitchCheck,
} from '../../../../../shared/processes/environment.mts';
import { TOOL_RUN_CEILING_MS } from '../../../../../shared/processes/deadlines.mts';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { engineConversation } from '../../../../../shared/engine/engine-conversation.mts';
import { fieldOf, fieldsOf, listOf, textOf } from '../../../../../shared/values/readers.mts';
import {
  SKIPPED_FILE_MARKER,
  STDERR_OUTPUT,
  type SkippedFile,
} from '../shared-graph/cruiser-process.mts';
import { type CliSettings, type Options, fields } from './cli-steps.mts';
import { cruiserAnswers } from './cruiser-answers.mts';
import type { Cruiser } from './cruiser-source.mts';
import { bareNamesFor } from '../engine-extract/bare-names.mts';
import { transpileProfile } from '../engine-extract/transpile/transpile-profile.mts';

export type EngineCruise = {
  readonly patterns: readonly string[];
  readonly settings: CliSettings;
  /** The options of the config with the ones of the request over them, as dependency-cruiser merges them. */
  readonly options: Options;
};

type TextOutput = { readonly write: (text: string) => unknown };

const ENGINE_SWITCH = 'NITPICKER_IMPORT_GRAPH_ENGINE';
const COMMAND = 'typescript-import-graph';
const OWN_FIELDS = new Set(['args', 'baseDir', 'config', 'ruleSet', 'validate']);
const RULE_LISTS = ['forbidden', 'allowed', 'allowedSeverity', 'required'];

const checkNotRequired = requiredSwitchCheck(ENGINE_SWITCH);

function configOf(options: Options): Options {
  const rules = fields(options['ruleSet']);
  const lists = RULE_LISTS.filter((name) => rules[name] !== undefined);
  return {
    ...Object.fromEntries(lists.map((name) => [name, rules[name]])),
    options: Object.fromEntries(Object.entries(options).filter(([name]) => !OWN_FIELDS.has(name))),
  };
}

async function requestOf(
  { patterns, settings, options }: EngineCruise,
  cruiser: Cruiser,
): Promise<Options> {
  const { transpileOptions } = settings;
  const extensions = await cruiser.exported('extract/transpile/meta.mjs', 'scannableExtensions');
  const compilerOptions = fieldOf(transpileOptions.tsConfig, 'options');
  const baseUrl = fieldOf(compilerOptions, 'baseUrl');
  const hasReferences = listOf(fieldOf(transpileOptions.tsConfig, 'projectReferences')).length > 0;
  return {
    baseDirectory: textOf(options['baseDir']),
    patterns,
    config: configOf(options),
    scannable: extensions,
    builtinModules,
    transpile: transpileProfile(transpileOptions) ?? null,
    mapping: (hasReferences ? undefined : bareNamesFor(options)?.entries) ?? null,
    ...(typeof baseUrl === 'string' ? { baseUrl } : {}),
    paths: Object.keys(fieldsOf(fieldOf(compilerOptions, 'paths'))),
  };
}

function engineFor(environment: Environment): string | undefined {
  if (environment[ENGINE_SWITCH] === 'off' || process.versions['pnp'] !== undefined) {
    return undefined;
  }
  const binary = findEngine(environment);
  if (binary === undefined) {
    checkNotRequired(environment, 'there is no engine binary');
  }
  return binary;
}

/** The engine asks for the files of a whole step of its walk at once, and lists them as dependency-cruiser meets them. */
function inWalkOrder(skipped: ReadonlyMap<string, SkippedFile>, text: string): SkippedFile[] {
  if (skipped.size < 2) {
    return [...skipped.values()];
  }
  const walked = listOf(fieldOf(JSON.parse(text), 'handedOver'));
  return walked.flatMap((file) => skipped.get(textOf(file)) ?? []);
}

/**
 * The graph the engine makes, or `undefined` when dependency-cruiser has to make it: there is no engine, the project
 * runs on Plug'n'Play, or the config holds what the engine does not follow, which is told on stderr.
 */
export async function engineGraphText(
  cruise: EngineCruise,
  cruiser: Cruiser,
  output: TextOutput = STDERR_OUTPUT,
): Promise<string | undefined> {
  const binary = engineFor(process.env);
  if (binary === undefined) {
    return undefined;
  }
  const { answer, skipped } = cruiserAnswers(cruise.settings, cruise.options, cruiser);
  const text = await engineConversation(COMMAND, {
    binary,
    environment: process.env,
    timeoutMs: TOOL_RUN_CEILING_MS,
    request: await requestOf(cruise, cruiser),
    answer,
  });
  if (text.startsWith('{"uncovered":')) {
    const reason = textOf(fieldOf(JSON.parse(text), 'uncovered'));
    checkNotRequired(process.env, reason);
    output.write(`dependency-cruiser makes the import graph itself: ${reason}\n`);
    return undefined;
  }
  for (const file of inWalkOrder(skipped, text)) {
    output.write(`${SKIPPED_FILE_MARKER}${JSON.stringify(file)}\n`);
  }
  return text;
}
