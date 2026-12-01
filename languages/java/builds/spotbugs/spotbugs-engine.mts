import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import {
  runEngineSync,
  writtenFile,
  type EngineCall,
  type EngineEnvironment as Environment,
  type EngineHooks,
} from '../../../../shared/engine/engine-run.mts';
import { fieldOf, listOf, parseJson, textsOf } from '../../../../shared/values/readers.mts';
import { engineSpotbugsFindingOf, spotbugsResultOf } from './spotbugs-results.mts';
import {
  type ProcessorKind,
  lombokMarksGenerated,
  processorKind,
  withoutLombokWrites,
} from './spotbugs-lombok.mts';
import { lombokVersionOf, marksGeneratedByDefault } from './spotbugs-lombok-version.mts';
import { DETECTORS } from './spotbugs-detectors.mts';
import { ON_ENGINE } from './spotbugs-patterns.mts';

export { ON_ENGINE } from './spotbugs-patterns.mts';

export type SpotbugsEnginePlan = {
  readonly reportDir: string;
  readonly sources: readonly string[];
  readonly classpath: readonly string[];
  readonly classes?: readonly string[];
  readonly processorPath: readonly string[];
  readonly processors?: ProcessorKind;
  readonly lombokVersion?: string;
  readonly javaHome: string;
};

export const SPOTBUGS_ENGINE_SARIF = 'spotbugs-engine.sarif';
export const SPOTBUGS_ENGINE_ARGUMENTS = 'spotbugs-engine-arguments.txt';
const EXCLUDE_FILE = 'spotbugs-engine-exclude.xml';
const SOURCES_FILE = 'spotbugs-engine-sources.txt';
const CLASSPATH_FILE = 'spotbugs-engine-classpath.txt';
const CLASSES_FILE = 'spotbugs-engine-classes.txt';
const REPORT_FILE = 'spotbugs-engine-report.json';

export function spotbugsPlanOf(plan: unknown): SpotbugsEnginePlan {
  return {
    reportDir: String(fieldOf(plan, 'reportDir')),
    sources: textsOf(fieldOf(plan, 'sources')),
    classpath: textsOf(fieldOf(plan, 'classpath')),
    classes: textsOf(fieldOf(plan, 'classes')),
    processorPath: textsOf(fieldOf(plan, 'processorPath')),
    javaHome: String(fieldOf(plan, 'javaHome')),
  };
}

function omittedDetectors(patterns: readonly string[]): string[] {
  return Object.entries(DETECTORS)
    .filter(([, reported]) => reported.every((pattern) => patterns.includes(pattern)))
    .map(([detector]) => detector);
}

function excludedPatterns(patterns: readonly string[]): string[] {
  const omitted = new Set(
    omittedDetectors(patterns).flatMap((detector) => DETECTORS[detector] ?? []),
  );
  return patterns.filter((pattern) => !omitted.has(pattern));
}

function excludeFilter(patterns: readonly string[]): string {
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<FindBugsFilter>',
    '  <Match>',
    `    <Bug pattern="${patterns.join(',')}"/>`,
    '  </Match>',
    '</FindBugsFilter>',
    '',
  ].join('\n');
}

export function spotbugsArgumentsFor(reportDir: string, patterns: readonly string[]): string[] {
  const omitted = omittedDetectors(patterns);
  const excluded = excludedPatterns(patterns);
  return [
    ...(omitted.length === 0 ? [] : ['-omitVisitors', omitted.join(',')]),
    ...(excluded.length === 0
      ? []
      : ['-exclude', writtenFile(path.join(reportDir, EXCLUDE_FILE), excludeFilter(excluded))]),
  ];
}

function engineReport(
  plan: SpotbugsEnginePlan,
  lombok: boolean,
  { binary, environment, run }: EngineCall,
): unknown {
  const sources = writtenFile(
    path.join(plan.reportDir, SOURCES_FILE),
    plan.sources.map((file) => `${file}\n`).join(''),
  );
  const lookup = writtenFile(path.join(plan.reportDir, CLASSPATH_FILE), plan.classpath.join('\n'));
  const classes = plan.classes ?? [];
  const compiled =
    lombok && classes.length > 0
      ? ['--classes', writtenFile(path.join(plan.reportDir, CLASSES_FILE), classes.join('\n'))]
      : [];
  const report = path.join(plan.reportDir, REPORT_FILE);
  rmSync(report, { force: true });
  const { status, stderr } = run(
    [
      '--files',
      sources,
      '--rules',
      '_SpotBugs',
      '--classpath',
      lookup,
      ...(lombok ? ['--lombok'] : []),
      ...compiled,
      '--out',
      report,
    ],
    {
      binary,
      environment: {
        ...environment,
        NP_SB_ONLY: ON_ENGINE.join(','),
        NITPICKER_JDK: plan.javaHome,
      },
    },
  );
  if (status !== 0) {
    throw new Error(stderr.trim());
  }
  const parsed = parseJson(readFileSync(report, 'utf8'));
  const unparsed = textsOf(fieldOf(parsed, 'syntaxErrorFiles'));
  if (unparsed.length > 0) {
    throw new Error(`it could not read ${unparsed[0] ?? ''}`);
  }
  return parsed;
}

function engineSarif(report: unknown, patterns: readonly string[]): string {
  const results = listOf(fieldOf(report, 'findings'))
    .map(engineSpotbugsFindingOf)
    .filter(({ rule }) => patterns.includes(rule))
    .map(spotbugsResultOf);
  return JSON.stringify({
    version: '2.1.0',
    runs: [{ tool: { driver: { name: 'SpotBugs', rules: [] } }, results }],
  });
}

function usable(plan: SpotbugsEnginePlan, binary: string | undefined): binary is string {
  return (
    binary !== undefined && plan.sources.length > 0 && existsSync(path.join(plan.javaHome, 'jmods'))
  );
}

function marked(plan: SpotbugsEnginePlan): boolean {
  const version = plan.lombokVersion ?? lombokVersionOf(plan.processorPath);
  return lombokMarksGenerated(plan.sources, marksGeneratedByDefault(version));
}

function processorsOn(plan: SpotbugsEnginePlan): ProcessorKind {
  const processors = plan.processors ?? processorKind(plan.processorPath);
  return processors === 'lombok' && !marked(plan) ? 'other' : processors;
}

export function withoutSpotbugsEngineReport(reportDir: string): void {
  for (const name of [SPOTBUGS_ENGINE_SARIF, EXCLUDE_FILE, SPOTBUGS_ENGINE_ARGUMENTS]) {
    rmSync(path.join(reportDir, name), { force: true });
  }
}

function enginePatterns(plan: SpotbugsEnginePlan, lombok: boolean): readonly string[] {
  return lombok ? withoutLombokWrites(ON_ENGINE, (plan.classes ?? []).length > 0) : ON_ENGINE;
}

export function spotbugsOnEngine(
  plan: SpotbugsEnginePlan,
  environment: Environment,
  { run = (argumentList, options) => runEngineSync(argumentList, options), log }: EngineHooks = {},
): string[] {
  withoutSpotbugsEngineReport(plan.reportDir);
  const binary = findEngine(environment);
  const processors = processorsOn(plan);
  if (!usable(plan, binary) || processors === 'other') {
    return [];
  }
  const lombok = processors === 'lombok';
  const patterns = enginePatterns(plan, lombok);
  try {
    const report = engineReport(plan, lombok, { binary, environment, run });
    writeFileSync(path.join(plan.reportDir, SPOTBUGS_ENGINE_SARIF), engineSarif(report, patterns));
    return spotbugsArgumentsFor(plan.reportDir, patterns);
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error);
    log?.write(
      `nitpicker: the engine did not run its SpotBugs patterns, SpotBugs runs them: ${reason}\n`,
    );
    withoutSpotbugsEngineReport(plan.reportDir);
    return [];
  }
}
