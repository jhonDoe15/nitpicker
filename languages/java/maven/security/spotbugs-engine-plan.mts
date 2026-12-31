import { existsSync, readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { type CompilerSettings, compilerOf } from '../compile-sets/compiler-types.mts';
import {
  type SpotbugsEnginePlan,
  startSpotbugsOnEngine,
  type SpotbugsEngineStart,
  withoutSpotbugsEngineReport,
} from '../../builds/spotbugs/spotbugs-engine.mts';
import {
  leftToSpotbugs,
  processorArgumentReason,
} from '../../builds/spotbugs/results/spotbugs-engine-notice.mts';
import type { EngineHooks } from '../../../../shared/engine/engine-run.mts';
import { declaredProcessorKind } from '../../builds/spotbugs/spotbugs-lombok.mts';
import { declaredLombokVersion } from '../../builds/spotbugs/spotbugs-lombok-version.mts';
import { levelOf } from '../../builds/spotbugs/processors/spotbugs-level.mts';
import { entriesRunProcessors } from '../../builds/spotbugs/processors/processor-entries.mts';
import {
  type WithAnsweredSets,
  mainClassFolders,
  mainSet,
} from '../compile-sets/answered-sets.mts';
import { jdkHome } from '../programs/jdk-home.mts';
import { sourceFileOf } from '../kotlin/java-classes.mts';
import {
  type GeneratedLocation,
  PROCESSOR_OUTPUT,
  buildDirectoryOf,
  generatedRoots,
} from '../generated/generated-roots.mts';
import { declaresNothing } from './codeless-source.mts';
import { walkedRoots } from '../generated/walked-roots.mts';
import { javaFiles } from '../lint/java-files.mts';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';

export type SpotbugsEngineInput = {
  readonly compileClasspath: readonly string[];
  readonly environment: Readonly<Record<string, string | undefined>>;
};

type EngineModule = GeneratedLocation &
  WithAnsweredSets & {
    readonly sourceRoots: readonly string[];
    readonly outputDirectory: string;
    readonly compiler: unknown;
  };
type PlanOptions = {
  readonly module: EngineModule;
  readonly reportDir: string;
  readonly compiler: CompilerSettings;
  readonly compileClasspath: readonly string[];
  readonly auxiliary: readonly string[];
  readonly javaHome: string;
  readonly environment?: SpotbugsEngineInput['environment'];
  readonly analyzeGenerated: boolean;
  readonly log?: EngineHooks['log'];
};

export function existingEntries(analyzed: readonly string[], entries: readonly string[]): string[] {
  const left = new Set(analyzed.map((folder) => path.resolve(folder)));
  return entries.filter((entry) => !left.has(path.resolve(entry)) && existsSync(entry));
}

const OTHER_FOLDERS_REASON = 'SpotBugs reads class folders that compileJava does not write';

/** Why SpotBugs itself has to read a module whose classes are not all javac's, as the Gradle tasks decide it. */
function otherFoldersReason(
  module: EngineModule,
  environment: SpotbugsEngineInput['environment'],
): string | undefined {
  const main = mainSet(module);
  if (main === undefined) {
    return undefined;
  }
  const compiled = new Set(main.sources);
  const elsewhere =
    mainClassFolders(module).length > 1 &&
    (Boolean(environment['NITPICKER_SPOTBUGS_JVM']?.trim()) ||
      main.listed.some((file) => !compiled.has(file)));
  return elsewhere || !existsSync(module.outputDirectory) ? OTHER_FOLDERS_REASON : undefined;
}

const UNCOMPILED = new Set(['package-info.java', 'module-info.java']);

type SourceNames = Map<string, ReadonlySet<string>>;

type SourceFile = { readonly root: string; readonly file: string };

type ClassLookup = { readonly classes: string; readonly named: SourceNames };

type ReadSource = { readonly name?: string };

function compiledFrom({ root, file }: SourceFile, { classes, named }: ClassLookup): boolean {
  const relative = path.relative(root, file);
  if (UNCOMPILED.has(path.basename(relative))) {
    return true;
  }
  const classFile = insideFolder(classes, relative.replace(/\.java$/u, '.class'), 'Class file');
  return (
    existsSync(classFile) || sourceNamesIn(path.dirname(classFile), named).has(path.basename(file))
  );
}

function sourceFileAt(file: string): ReadSource {
  try {
    const name = sourceFileOf(readFileSync(file));
    return name === undefined ? {} : { name };
  } catch {
    return {};
  }
}

function sourceNamesIn(directory: string, named: SourceNames): ReadonlySet<string> {
  const known = named.get(directory);
  if (known !== undefined) {
    return known;
  }
  const names = new Set(
    existsSync(directory)
      ? readdirSync(directory)
          .filter((name) => name.endsWith('.class'))
          .flatMap((name) => sourceFileAt(path.join(directory, name)).name ?? [])
      : [],
  );
  named.set(directory, names);
  return names;
}

const ENGINE_LOG = process.stderr;

export function noteLeftToSpotbugs(reportDir: string, reason: string): void {
  leftToSpotbugs(reportDir, reason, { log: ENGINE_LOG });
}

function uncompiledReason(
  module: EngineModule,
  sources: readonly SourceFile[],
): string | undefined {
  const lookup: ClassLookup = { classes: module.outputDirectory, named: new Map() };
  const uncompiled = sources.find(
    (source) => !(compiledFrom(source, lookup) || declaresNothing(source.file)),
  );
  return uncompiled === undefined ? undefined : `it found no class file for ${uncompiled.file}`;
}

function declinedReason(compiler: CompilerSettings): string | undefined {
  const option =
    compiler.proc === 'none'
      ? undefined
      : compiler.compilerArgs.find((argument) => PROCESSOR_OPTIONS.has(argument));
  return option === undefined ? undefined : processorArgumentReason(option);
}

const PROCESSOR_OPTIONS = new Set([
  '-processor',
  '-processorpath',
  '--processor-path',
  '--processor-module-path',
]);

function processorsOf(
  { compiler, module }: Pick<PlanOptions, 'compiler' | 'module'>,
  compileClasspath: readonly string[],
): Pick<SpotbugsEnginePlan, 'processorPath' | 'processors' | 'lombokVersion' | 'runsProcessors'> {
  if (compiler.proc === 'none') {
    return { processorPath: [], processors: 'none', runsProcessors: false };
  }
  const answered = mainSet(module)?.processorPath;
  if (answered !== undefined) {
    return { processorPath: [...answered], runsProcessors: entriesRunProcessors(answered) };
  }
  if (compiler.processorPaths !== undefined && compiler.processorPaths.length > 0) {
    const lombokVersion = declaredLombokVersion(compiler.processorPaths);
    return {
      processorPath: [],
      processors: declaredProcessorKind(compiler.processorPaths),
      runsProcessors: true,
      ...(lombokVersion === undefined ? {} : { lombokVersion }),
    };
  }
  return {
    processorPath: [...compileClasspath],
    runsProcessors: entriesRunProcessors(compileClasspath),
  };
}

function processorOutputOf(module: EngineModule): string {
  return mainSet(module)?.processorOutput ?? path.join(buildDirectoryOf(module), PROCESSOR_OUTPUT);
}

function compiledSources(module: EngineModule): {
  readonly files: readonly string[];
  readonly reason?: string | undefined;
} {
  const answered = mainSet(module);
  if (answered !== undefined) {
    return { files: answered.sources };
  }
  const roots = module.sourceRoots.filter((root) => existsSync(root));
  const sources = roots.flatMap((root) =>
    javaFiles(walkedRoots(module, [root])).map((file) => ({ root, file })),
  );
  return { files: sources.map(({ file }) => file), reason: uncompiledReason(module, sources) };
}

export function spotbugsEnginePlan({
  module,
  reportDir,
  compiler,
  compileClasspath,
  auxiliary,
  javaHome,
  analyzeGenerated,
  environment = {},
  log,
}: PlanOptions): SpotbugsEnginePlan | undefined {
  const sources = compiledSources(module);
  const output = processorOutputOf(module);
  const generated = [...generatedRoots(module, module.sourceRoots), output].filter((root) =>
    existsSync(root),
  );
  const reason =
    otherFoldersReason(module, environment) ?? sources.reason ?? declinedReason(compiler);
  if (reason !== undefined) {
    leftToSpotbugs(reportDir, reason, { log });
    return undefined;
  }
  const folders = mainClassFolders(module);
  const others = folders.slice(1);
  return {
    reportDir,
    sources: sources.files.toSorted(),
    classpath: [
      ...others,
      ...existingEntries([module.outputDirectory, ...folders], compileClasspath),
    ],
    auxiliary: [...others, ...auxiliary],
    classes: [module.outputDirectory],
    projectArguments: compiler.compilerArgs,
    processorOutputs: [output],
    generatedRoots: generated,
    analyzeGenerated,
    ...processorsOf({ compiler, module }, compileClasspath),
    ...levelOf(module.answered === undefined ? compiler : {}),
    javaHome,
  };
}

export function startSpotbugsEngine(
  {
    module,
    reportDir,
    auxiliary,
    analyzeGenerated,
  }: {
    readonly module: EngineModule;
    readonly reportDir: string;
    readonly auxiliary: readonly string[];
    readonly analyzeGenerated: boolean;
  },
  engine: SpotbugsEngineInput | undefined,
): SpotbugsEngineStart | undefined {
  withoutSpotbugsEngineReport(reportDir);
  if (engine === undefined) {
    return undefined;
  }
  const plan = spotbugsEnginePlan({
    module,
    reportDir,
    compiler: compilerOf(module.compiler),
    compileClasspath: engine.compileClasspath,
    auxiliary,
    javaHome: jdkHome(engine.environment),
    environment: engine.environment,
    analyzeGenerated,
    log: ENGINE_LOG,
  });
  return plan === undefined
    ? undefined
    : startSpotbugsOnEngine(plan, engine.environment, { log: ENGINE_LOG });
}
