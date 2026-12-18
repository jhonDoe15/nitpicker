import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import {
  BUILD_DECLARED_TOOLS,
  GRADLE_PRESETS,
  PROJECT_TOOL_CONFIGS,
  precedenceToolNames,
} from '../catalog/gradle-presets.mts';
import { JAVA_BUILD_TOOLS } from '../catalog/java-build.mts';
import { KOTLIN_FORMATTERS } from '../catalog/kotlin/kotlin-settings.mts';
import { sharedRouteRule } from '../../../shared/exceptions/routes.mts';
import { INLINE_SUPPRESSION_RULE } from './suppressions/java-suppressions.mts';
import {
  FILE_LIMIT_THRESHOLDS,
  TEST_TIME_THRESHOLDS,
  parseArguments,
  toolDigest,
  withInventory,
  type ConfigureOptions,
  type InvocationContext,
  type JavaAnalyzer,
  type ParsedArguments,
  type RunnerConfig,
  type ToolSettings,
} from './typed/java-policy-types.mts';
import { textOf } from '../../../shared/values/readers.mts';
import type { JavaFinding } from './typed/java-values.mts';

const MOVES_OPTION = '--baseline-moves-file';

export function parseJavaRunnerArguments(argumentList: readonly string[]): ParsedArguments {
  const at = argumentList.indexOf(MOVES_OPTION);
  const movesFile = at === -1 ? undefined : argumentList[at + 1];
  if (
    at !== -1 &&
    !(movesFile !== undefined && existsSync(movesFile) && statSync(movesFile).isFile())
  ) {
    throw new Error(`${MOVES_OPTION} must be a file`);
  }
  const parsed = parseArguments(at === -1 ? argumentList : argumentList.toSpliced(at, 2), {
    runner: 'java-runner.mjs',
    choices: {
      '--preset': GRADLE_PRESETS,
      '--kotlin-formatter': KOTLIN_FORMATTERS,
      '--build-tool': JAVA_BUILD_TOOLS,
    },
    precedenceTools: precedenceToolNames(),
  });
  return movesFile === undefined
    ? parsed
    : { ...parsed, policy: { ...parsed.policy, baselineMovesFile: movesFile } };
}

function movesArguments(
  analyzer: JavaAnalyzer,
  { baselineMovesFile }: InvocationContext,
): string[] {
  return baselineMovesFile === undefined || !GRADLE_PRESETS.includes(analyzer.name)
    ? []
    : [MOVES_OPTION, baselineMovesFile];
}

function javaArguments({
  buildTool,
  analyzeGeneratedSources,
  neverReturns,
}: NonNullable<RunnerConfig['java']>): string[] {
  return [
    ...(buildTool === undefined ? [] : ['--build-tool', buildTool]),
    ...(analyzeGeneratedSources ? ['--analyze-generated-sources', 'true'] : []),
    ...(neverReturns === undefined ? [] : ['--never-returns', JSON.stringify(neverReturns)]),
  ];
}

function runnerArguments({
  thresholds = {},
  exclude = [],
  exceptions = [],
  kotlin = {},
  java = { analyzeGeneratedSources: false },
  mutationOff = false,
  buildOff = false,
  duplicates = {},
  tools = {},
  testConsole = {},
}: RunnerConfig): string[] {
  const fileLimits = chosenThresholds(thresholds, FILE_LIMIT_THRESHOLDS);
  const testSeconds = chosenThresholds(thresholds, TEST_TIME_THRESHOLDS);
  return [
    ...(thresholds['crapLimit'] === undefined
      ? []
      : ['--crap-limit', textOf(thresholds['crapLimit'])]),
    ...exclude.flatMap((glob) => ['--exclude', glob]),
    ...(fileLimits === undefined ? [] : ['--file-limits', JSON.stringify(fileLimits)]),
    ...(testSeconds === undefined ? [] : ['--test-seconds', JSON.stringify(testSeconds)]),
    ...(testConsole.allow === undefined
      ? []
      : ['--test-console-allow', JSON.stringify(testConsole.allow)]),
    ...exceptions.flatMap((exception) => ['--exception', exceptionArgument(exception)]),
    ...(kotlin.formatter === undefined ? [] : ['--kotlin-formatter', kotlin.formatter]),
    ...(mutationOff ? ['--mutation', 'off'] : []),
    ...(buildOff ? ['--build', 'off'] : []),
    ...javaArguments(java),
    ...(kotlin.detektConfig === undefined ? [] : ['--kotlin-detekt-config', kotlin.detektConfig]),
    ...(duplicates.skippedFolders === undefined
      ? []
      : ['--duplicate-skipped-folders', JSON.stringify(duplicates.skippedFolders)]),
    ...precedenceToolNames().flatMap((tool) => {
      const setting = tools[tool];
      return setting === undefined ? [] : [`--${tool}-precedence`, setting.precedence.join(',')];
    }),
  ];
}

export function configureJavaAnalyzer(
  analyzer: JavaAnalyzer,
  options: ConfigureOptions,
): JavaAnalyzer {
  const { legacyInventory, tools = {}, styleFiles } = options;
  const adapterArguments = runnerArguments(options);
  if (adapterArguments.length === 0 && legacyInventory === undefined) {
    return analyzer;
  }
  const configurationHash = hashWithArguments(analyzer.configurationHash, adapterArguments);
  const projectConfigDirectories = [...PROJECT_TOOL_CONFIGS]
    .filter(([tool]) => tools[tool]?.precedence.includes('project'))
    .map(([, file]) => path.dirname(file));
  const declared = declaredPrecedence(tools);
  const configured = {
    ...analyzer,
    configurationHash,
    ...(projectConfigDirectories.length === 0 && styleFiles === undefined && declared === undefined
      ? {}
      : {
          resolveConfigurationHash: (policyRoot: string) =>
            hashWithProjectConfigs(configurationHash, policyRoot, {
              directories: projectConfigDirectories,
              files: styleFiles?.(policyRoot) ?? [],
              declared: declared === undefined ? undefined : toolDigest(declared, policyRoot),
            }),
        }),
    createInvocation: (context: InvocationContext) => {
      const invocation = analyzer.createInvocation(context);
      return {
        ...invocation,
        args: [
          ...invocation.args,
          ...adapterArguments,
          '--snapshot',
          context.snapshot ?? 'head',
          ...(context.projectPolicyRoot === undefined
            ? []
            : ['--policy-root', context.projectPolicyRoot]),
          ...(context.baselineRoot === undefined ? [] : ['--baseline-root', context.baselineRoot]),
          ...(context.logRoot === undefined
            ? []
            : ['--log-root', context.logRoot, '--log-label', textOf(context.logLabel)]),
          ...movesArguments(analyzer, context),
        ],
      };
    },
  };
  return legacyInventory === undefined ? configured : withInventory(configured, legacyInventory);
}

function exceptionArgument({
  rule,
  paths,
  function: functionName,
}: NonNullable<RunnerConfig['exceptions']>[number]): string {
  return JSON.stringify({
    rule,
    paths,
    ...(functionName === undefined ? {} : { function: functionName }),
  });
}

function declaredPrecedence(
  tools: ToolSettings,
): Record<string, readonly string[] | undefined> | undefined {
  const listed = BUILD_DECLARED_TOOLS.filter((tool) => tools[tool]?.precedence.includes('project'));
  return listed.length === 0
    ? undefined
    : Object.fromEntries(listed.map((tool) => [tool, tools[tool]?.precedence]));
}

function hashWithProjectConfigs(
  configurationHash: string,
  policyRoot: string,
  {
    directories,
    files,
    declared,
  }: { directories: string[]; files: string[]; declared: string | undefined },
): string {
  const hash = createHash('sha256').update(configurationHash);
  if (declared !== undefined) {
    hash.update(`declared\0${declared}\0`);
  }
  const named = [
    ...directories.flatMap((directory) => filesUnder(policyRoot, directory)),
    ...files.map((file) => path.relative(policyRoot, file)),
  ];
  for (const file of named) {
    const absolute = path.resolve(policyRoot, file);
    if (existsSync(absolute)) {
      const content = readFileSync(absolute);
      hash.update(`${file}\0${String(content.length)}\0`).update(content);
    }
  }
  return hash.digest('hex');
}

function filesUnder(root: string, directory: string): string[] {
  const base = path.resolve(root);
  const absolute = path.resolve(base, directory);
  if (!absolute.startsWith(base + path.sep)) {
    return [];
  }
  if (!existsSync(absolute)) {
    return [];
  }
  return readdirSync(absolute, { withFileTypes: true, recursive: true })
    .filter((entry) => entry.isFile())
    .map((entry) => path.relative(root, path.join(entry.parentPath, entry.name)))
    .sort();
}

function chosenThresholds(
  thresholds: Readonly<Record<string, unknown>>,
  keys: readonly string[],
): Record<string, unknown> | undefined {
  const limits = keys.filter((key) => thresholds[key] !== undefined);
  return limits.length === 0
    ? undefined
    : Object.fromEntries(limits.map((key) => [key, thresholds[key]]));
}

function hashWithArguments(configurationHash: string, adapterArguments: string[]): string {
  return adapterArguments.length === 0
    ? configurationHash
    : createHash('sha256')
        .update(configurationHash)
        .update(JSON.stringify(adapterArguments))
        .digest('hex');
}

const LINT_TOOLS: readonly string[] = ['archunit'];

export function javaRouteRule(finding: JavaFinding): string | undefined {
  return LINT_TOOLS.includes(finding.tool) && finding.rule !== INLINE_SUPPRESSION_RULE
    ? `${finding.tool}/${finding.rule}`
    : sharedRouteRule(finding);
}
