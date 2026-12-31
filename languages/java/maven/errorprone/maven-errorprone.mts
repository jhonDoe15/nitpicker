import { createHash } from 'node:crypto';
import { existsSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { GRADLE_DIRECTORY } from '../../catalog/java-build.mts';
import type { JavaEnvironment, JavaSpawn } from '../../adapters/typed/java-values.mts';
import { javaFiles } from '../maven-lint.mts';
import { runJava } from '../programs/java-command.mts';
import { compiledProgram, programSources } from '../programs/helper-programs.mts';
import { fieldOf, numberOr, textsOf } from '../../../../shared/values/readers.mts';
import type { Classpaths } from '../typed/maven-values.mts';
import { type ToolClasspaths, resolvedTool } from '../typed/kotlin-types.mts';
import {
  type CompilerSettings,
  type SourceModule,
  compilerOf,
} from '../compile-sets/compiler-types.mts';
import { type Modular, compileSets, isModular } from '../compile-sets/compile-sets.mts';
import { writeArguments } from './errorprone-arguments.mts';
import { ERROR_PRONE_SKIPPED } from '../../adapters/reporting/skips/skipped-tools.mts';
import { errorProneJava, isNoFittingJdk, skipWithoutJdk } from '../jdk/maven-jdk.mts';
import { toolHeapFlags, toolSlots } from '../parallel/slots/tool-slots.mts';
import { analyzesGenerated, generatedRoots } from '../generated/generated-roots.mts';
import { mavenBudget } from '../../adapters/gradle-wrapper/gradle-budget.mts';
import {
  argumentFilesToCompile,
  errorProneOnEngine,
  javaHomeOf,
} from '../../builds/errorprone/errorprone-engine.mts';
import { ENGINE_REPORT } from '../../builds/errorprone/engine-diagnostics.mts';
import { walkedRoots } from '../generated/walked-roots.mts';

export type ErrorProneContext = {
  readonly module: SourceModule;
  readonly reportDir: string;
  readonly tools: ToolClasspaths;
  readonly classpaths: Classpaths;
  readonly configs: unknown;
  readonly spawn?: JavaSpawn | undefined;
  readonly timeoutMs?: number | undefined;
  readonly environment: JavaEnvironment;
  readonly besideModules?: boolean | undefined;
};

const ERROR_PRONE = 'errorprone';
const ERROR_PRONE_TOOL = 'Error Prone';
const RUNNER_DIRECTORY = path.join(GRADLE_DIRECTORY, ERROR_PRONE);
const REPORT_DIRECTORY = path.join(RUNNER_DIRECTORY, 'report');
const COMPILER_PACKAGES = [
  ...['api', 'file', 'main', 'model', 'parser'],
  ...['processing', 'tree', 'util', 'code', 'comp'],
];
const JVM_FLAGS = [
  ...COMPILER_PACKAGES.map(
    (name) => `--add-exports=jdk.compiler/com.sun.tools.javac.${name}=ALL-UNNAMED`,
  ),
  ...['code', 'comp'].map(
    (name) => `--add-opens=jdk.compiler/com.sun.tools.javac.${name}=ALL-UNNAMED`,
  ),
];
const ERROR_PRONE_SHARES = 2;
const DEADLINE_MARGIN_MS = 30_000;
const OWN_JARS = /^(?:error_prone_|nullaway-)/u;

const KEY_LENGTH = 16;

export function processorTool(
  compiler: Pick<CompilerSettings, 'processorPaths' | 'processorRepositories'>,
):
  | {
      readonly name: string;
      readonly coordinates: string[];
      readonly repositories?: string[];
    }
  | undefined {
  if (compiler.processorPaths === undefined || compiler.processorPaths.length === 0) {
    return undefined;
  }
  const repositories = compiler.processorRepositories ?? [];
  const key = createHash('sha256')
    .update([...compiler.processorPaths, ...repositories].join('\n'))
    .digest('hex');
  return {
    name: `processors-${key.slice(0, KEY_LENGTH)}`,
    coordinates: compiler.processorPaths,
    ...(repositories.length === 0 ? {} : { repositories }),
  };
}

function declaredProcessors(
  configured: { readonly name: string } | undefined,
  tools: ToolClasspaths,
): readonly string[] {
  return configured === undefined ? [] : resolvedTool(tools, configured.name);
}

function isOwnJar(entry: string): boolean {
  return OWN_JARS.test(path.basename(entry));
}

export function processorPath(
  classpath: readonly string[],
  compiler: Pick<CompilerSettings, 'processorPaths' | 'processorRepositories' | 'proc'>,
  tools: ToolClasspaths,
): readonly string[] {
  if (compiler.proc === 'none') {
    return [];
  }
  const configured = processorTool(compiler);
  const found =
    compiler.processorPaths === undefined ? classpath : declaredProcessors(configured, tools);
  return found.filter((entry) => !isOwnJar(entry));
}

function usesPreview(compiler: CompilerSettings): boolean {
  return [compiler, compiler.test ?? compiler].some((settings) =>
    settings.compilerArgs.includes('--enable-preview'),
  );
}

export function runnerFlags(
  timeoutMs: number = numberOr(fieldOf(mavenBudget(), 'commandTimeoutMs'), 0),
  { slots = toolSlots(), now = Date.now(), besideModules = false } = {},
): string[] {
  const pool = [
    `-Dnitpicker.errorprone.workers=${String(slots)}`,
    ...toolHeapFlags(besideModules ? slots : Math.max(1, slots / ERROR_PRONE_SHARES)),
  ];
  return Number.isFinite(timeoutMs) && timeoutMs > DEADLINE_MARGIN_MS
    ? [...pool, `-Dnitpicker.errorprone.deadline=${String(now + timeoutMs - DEADLINE_MARGIN_MS)}`]
    : pool;
}

export function processorOutput(
  module: Pick<SourceModule, 'basedir' | 'outputDirectory'>,
  compiler: Pick<CompilerSettings, 'generatedSources' | 'test'>,
  sourceSet: 'main' | 'test',
): string {
  const test = sourceSet === 'test';
  const configured = test ? compiler.test?.generatedSources : compiler.generatedSources;
  return configured === undefined
    ? path.join(
        path.dirname(module.outputDirectory),
        test ? 'generated-test-sources/test-annotations' : 'generated-sources/annotations',
      )
    : path.resolve(module.basedir, configured);
}

function argumentFilesOf(
  { module, reportDir, tools, classpaths, configs }: ErrorProneContext,
  compiler: CompilerSettings,
  modular: Modular,
): string[] {
  const work = path.join(reportDir, ERROR_PRONE);
  rmSync(work, { recursive: true, force: true });
  const declaredFlags = textsOf(fieldOf(fieldOf(configs, ERROR_PRONE), 'arguments'));
  const files = { main: javaFiles(module.sourceRoots), test: javaFiles(module.testSourceRoots) };
  return compileSets({ module, classpaths, files }, compiler, modular).flatMap((set) =>
    writeArguments(work, {
      ...set,
      processors: [
        ...resolvedTool(tools, ERROR_PRONE),
        ...(set.processorPath?.filter((entry) => !isOwnJar(entry)) ??
          processorPath(set.classpath, compiler, tools)),
      ],
      flags: declaredFlags,
      skipRoots: analyzesGenerated(configs) ? undefined : generatedRoots(module, set.roots),
      processorOutput:
        set.processorOutput ?? processorOutput(module, compiler, set.test ? 'test' : 'main'),
    }),
  );
}

export type Prepared = {
  readonly report: string;
  readonly argumentFiles: string[];
  readonly java: string;
};

/** Writes the arguments file of every source set of the module and picks the JDK Error Prone runs on. */
export function prepareErrorProne(context: ErrorProneContext, modular: Modular): Prepared {
  const { module, reportDir, spawn, environment } = context;
  const report = path.join(reportDir, 'errorprone.json');
  const compiler = compilerOf(module.compiler);
  const argumentFiles = argumentFilesOf(context, compiler, modular);
  rmSync(path.join(reportDir, ENGINE_REPORT), { force: true });
  const java =
    argumentFiles.length === 0
      ? ''
      : errorProneJava({ preview: usesPreview(compiler), spawn, environment });
  return { report, argumentFiles, java };
}

/** What Error Prone's own compile reports for the sets the engine handed back, after the engine step. */
export function finishErrorProne(
  context: ErrorProneContext,
  { report, argumentFiles, java }: Prepared,
): void {
  const compiled = argumentFilesToCompile(argumentFiles);
  if (compiled.length === 0) {
    writeFileSync(report, '[]\n');
    return;
  }
  runReport(context, java, { report, argumentFiles: compiled });
}

function analyze(context: ErrorProneContext, modular: Modular): void {
  const { reportDir, environment } = context;
  const prepared = prepareErrorProne(context, modular);
  if (prepared.argumentFiles.length === 0) {
    writeFileSync(prepared.report, '[]\n');
    return;
  }
  const { argumentFiles, java } = prepared;
  errorProneOnEngine({ reportDir, argumentFiles, javaHome: javaHomeOf(java) }, environment);
  finishErrorProne(context, prepared);
}

function runReport(
  { module, spawn, timeoutMs, besideModules }: ErrorProneContext,
  java: string,
  { report, argumentFiles }: { readonly report: string; readonly argumentFiles: readonly string[] },
): void {
  const classes = compiledProgram({
    tool: ERROR_PRONE_TOOL,
    name: 'errorprone-report',
    sources: programSources(REPORT_DIRECTORY, { recursive: true }),
    root: REPORT_DIRECTORY,
    version: '1',
    libraries: [],
    cwd: module.basedir,
    spawn,
    timeoutMs,
    java,
  });
  runJava({
    java,
    spawn,
    timeoutMs,
    tool: ERROR_PRONE_TOOL,
    classpath: [classes],
    mainClass: 'nitpicker.errorprone.ErrorProneReport',
    jvmArgs: [...JVM_FLAGS, ...runnerFlags(timeoutMs, { besideModules })],
    args: [report, path.join(RUNNER_DIRECTORY, 'checks.json'), ...argumentFiles],
    cwd: module.basedir,
    environment: 'without-engine-log',
    accept: (result) => result.status === 0 && existsSync(report),
  });
}

function analyzeWithFallback(context: ErrorProneContext): void {
  const modular = isModular(javaFiles(walkedRoots(context.module, context.module.sourceRoots)));
  try {
    analyze(context, modular);
  } catch (error) {
    if (!modular || isNoFittingJdk(error)) {
      throw error;
    }
    analyze(context, 'all');
  }
}

export function runErrorProne(context: ErrorProneContext): void {
  skipWithoutJdk(
    {
      reportDir: context.reportDir,
      file: ERROR_PRONE_SKIPPED,
      placeholders: { 'errorprone.json': '[]\n' },
    },
    () => {
      analyzeWithFallback(context);
    },
  );
}
