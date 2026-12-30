import { writeFileSync } from 'node:fs';
import { builtinModules } from 'node:module';
import { TOOL_RUN_CEILING_MS } from '../../../../../shared/processes/deadlines.mts';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { engineEnvironment } from '../../../../../shared/engine/engine-environment.config.mts';
import { NOT_FOUND, runEngineSync } from '../../../../../shared/engine/engine-run.mts';
import { engineConversation } from '../../../../../shared/engine/conversation/engine-conversation.mts';
import { fieldOf, fieldsOf, listOf, textOf } from '../../../../../shared/values/readers.mts';
import {
  SKIPPED_FILE_MARKER,
  STDERR_OUTPUT,
  type SkippedFile,
} from '../cruiser/cruiser-process.mts';
import { type CliSettings, type Options, fields } from '../cruiser/cli-steps.mts';
import { cruiserAnswers } from './cruiser-answers.mts';
import type { Cruiser } from '../cruiser/cruiser-source.mts';
import { graphFileBeside } from './graph-checks.mts';
import { pathMapping } from './path-mapping.mts';
import { transpileProfile } from './transpile-profile.mts';

export type EngineCruise = {
  readonly patterns: readonly string[];
  readonly settings: CliSettings;
  /** The options of the config with the ones of the request over them, as dependency-cruiser merges them. */
  readonly options: Options;
  readonly checks?: string | undefined;
};

type TextOutput = { readonly write: (text: string) => unknown };

const COMMAND = 'typescript-import-graph';
const UNCOVERED = '{"uncovered":';
const PLUG_AND_PLAY = `${UNCOVERED}"Plug'n'Play"}`;
const OWN_FIELDS = new Set(['args', 'baseDir', 'config', 'ruleSet', 'validate']);
const RULE_LISTS = ['forbidden', 'allowed', 'allowedSeverity', 'required'];

function configOf(options: Options): Options {
  const rules = fields(options['ruleSet']);
  const lists = RULE_LISTS.filter((name) => rules[name] !== undefined);
  return {
    ...Object.fromEntries(lists.map((name) => [name, rules[name]])),
    options: Object.fromEntries(Object.entries(options).filter(([name]) => !OWN_FIELDS.has(name))),
  };
}

async function requestOf(
  { patterns, settings, options, checks }: EngineCruise,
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
    mapping: (hasReferences ? undefined : pathMapping(options)) ?? null,
    ...(typeof baseUrl === 'string' ? { baseUrl } : {}),
    ...(checks === undefined ? {} : { checks }),
    paths: Object.keys(fieldsOf(fieldOf(compilerOptions, 'paths'))),
  };
}

function engineBinary(): string {
  const binary = findEngine(engineEnvironment());
  if (binary === undefined) {
    throw new Error(NOT_FOUND.stderr);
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
 * The graph the engine makes, or `undefined` when dependency-cruiser has to make it: the project runs on Plug'n'Play,
 * or the config holds what the engine does not follow, which is told on stderr.
 */
export async function engineGraphText(
  cruise: EngineCruise,
  cruiser: Cruiser,
  output: TextOutput = STDERR_OUTPUT,
): Promise<string | undefined> {
  const { answer, skipped } = cruiserAnswers(cruise.settings, cruise.options, cruiser);
  const binary = engineBinary();
  const text =
    process.versions['pnp'] === undefined
      ? await engineConversation(COMMAND, {
          binary,
          environment: engineEnvironment(),
          timeoutMs: TOOL_RUN_CEILING_MS,
          request: await requestOf(cruise, cruiser),
          answer,
        })
      : PLUG_AND_PLAY;
  if (text.startsWith(UNCOVERED)) {
    const reason = textOf(fieldOf(JSON.parse(text), 'uncovered'));
    output.write(`dependency-cruiser makes the import graph itself: ${reason}\n`);
    return undefined;
  }
  for (const file of inWalkOrder(skipped, text)) {
    output.write(`${SKIPPED_FILE_MARKER}${JSON.stringify(file)}\n`);
  }
  return text;
}

/** Has the engine check the graph that dependency-cruiser made, which is kept where the engine keeps its own. */
export function checkedCruise(text: string, checks: string): string {
  const report = graphFileBeside(checks);
  writeFileSync(report, text);
  const run = runEngineSync([COMMAND, '--report', report, '--checks', checks], {
    binary: engineBinary(),
    environment: engineEnvironment(),
    timeoutMs: TOOL_RUN_CEILING_MS,
  });
  if (run.status !== 0) {
    throw new Error(run.stderr.trim());
  }
  return run.stdout;
}
