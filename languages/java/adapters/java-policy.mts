import { existsSync, statSync } from 'node:fs';
import path from 'node:path';
import { GRADLE_PRESETS } from '../catalog/gradle-presets.mts';
import {
  BUILD_DECLARED_TOOLS,
  PROJECT_TOOL_CONFIGS,
  precedenceToolNames,
} from '../../../core/tooling/runner-language/precedence-tools.mts';
import { configureRunnerAnalyzer } from '../../../core/tooling/runner-language/configure/configure-runner.mts';
import type {
  InvocationContext,
  LanguageConfiguration,
  RunnerAnalyzer,
  ToolSettings,
} from '../../../core/tooling/runner-language/configure/configure-types.mts';
import { JAVA_BUILD_TOOLS } from '../catalog/java-build.mts';
import { KOTLIN_FORMATTERS } from '../catalog/kotlin/kotlin-settings.mts';
import { sharedRouteRule } from '../../../shared/exceptions/routes.mts';
import { INLINE_SUPPRESSION_RULE } from './suppressions/java-suppressions.mts';
import {
  parseArguments,
  toolDigest,
  type JavaConfigureOptions,
  type JavaRunnerConfig,
  type ParsedArguments,
} from './typed/java-policy-types.mts';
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
  analyzer: RunnerAnalyzer,
  { baselineMovesFile }: InvocationContext,
): string[] {
  return baselineMovesFile === undefined || !GRADLE_PRESETS.includes(analyzer.name)
    ? []
    : [MOVES_OPTION, baselineMovesFile];
}

function javaArguments({
  java = { analyzeGeneratedSources: false },
  kotlin = {},
}: JavaRunnerConfig): string[] {
  const { buildTool, analyzeGeneratedSources, neverReturns } = java;
  return [
    ...(buildTool === undefined ? [] : ['--build-tool', buildTool]),
    ...(analyzeGeneratedSources ? ['--analyze-generated-sources', 'true'] : []),
    ...(neverReturns === undefined ? [] : ['--never-returns', JSON.stringify(neverReturns)]),
    ...(kotlin.detektConfig === undefined ? [] : ['--kotlin-detekt-config', kotlin.detektConfig]),
  ];
}

function declaredPrecedence(tools: ToolSettings): ((policyRoot: string) => string) | undefined {
  const listed = BUILD_DECLARED_TOOLS.filter((tool) => tools[tool]?.precedence.includes('project'));
  if (listed.length === 0) {
    return undefined;
  }
  const declared = Object.fromEntries(listed.map((tool) => [tool, tools[tool]?.precedence]));
  return (policyRoot) => toolDigest(declared, policyRoot);
}

export const JAVA_CONFIGURATION: LanguageConfiguration<JavaConfigureOptions> = {
  formatterArguments: ({ kotlin = {} }) =>
    kotlin.formatter === undefined ? [] : ['--kotlin-formatter', kotlin.formatter],
  buildArguments: javaArguments,
  projectConfigDirectories: (tools) =>
    [...PROJECT_TOOL_CONFIGS]
      .filter(([tool]) => tools[tool]?.precedence.includes('project'))
      .map(([, file]) => path.dirname(file)),
  declaredDigest: declaredPrecedence,
  movesArguments,
};

export function configureJavaAnalyzer(
  analyzer: RunnerAnalyzer,
  options: JavaConfigureOptions,
): RunnerAnalyzer {
  return configureRunnerAnalyzer(analyzer, options, JAVA_CONFIGURATION);
}

const LINT_TOOLS: readonly string[] = ['archunit'];

export function javaRouteRule(finding: JavaFinding): string | undefined {
  return LINT_TOOLS.includes(finding.tool) && finding.rule !== INLINE_SUPPRESSION_RULE
    ? `${finding.tool}/${finding.rule}`
    : sharedRouteRule(finding);
}
