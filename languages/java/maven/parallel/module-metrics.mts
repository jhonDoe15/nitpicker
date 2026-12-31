import { existsSync } from 'node:fs';
import path from 'node:path';
import { javaCommand } from '../maven-command.mts';
import { runJava } from '../programs/java-command.mts';
import { compiledProgram, programSources } from '../programs/helper-programs.mts';
import { skipWithoutJdk, sourceLevel, structureJava } from '../jdk/maven-jdk.mts';
import { STRUCTURE_SKIPPED } from '../../adapters/reporting/skips/skipped-tools.mts';
import { relativeTo } from '../paths/module-paths.mts';
import { GRADLE_DIRECTORY } from '../../catalog/java-build.mts';
import { writeJdepsReports } from '../../builds/classes/jdeps-reports.mts';
import { lintedRoots } from '../generated/walked-roots.mts';
import type { JavaEnvironment } from '../../adapters/typed/java-values.mts';
import type { GeneratedLocation } from '../generated/generated-roots.mts';
import type { MavenModule } from '../typed/maven-values.mts';
import type { ModuleTools, SpawnSettings } from '../typed/module-run.mts';
import { structureSteps } from '../../builds/structure/structure-engine.mts';
import { runSteps, type EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';

const STRUCTURE_TOOL = 'StructureMetrics';

type MetricsOptions = SpawnSettings & {
  readonly module: Pick<MavenModule, 'basedir' | 'sourceRoots'> &
    GeneratedLocation & { readonly compiler?: unknown };
  readonly reportDir: string;
  readonly configs?: unknown;
  readonly environment?: JavaEnvironment | undefined;
};

export function* structureTask(options: MetricsOptions): EngineSteps<void> {
  const { module, reportDir, configs, environment } = options;
  const roots = lintedRoots(module, module.sourceRoots, configs)
    .filter((root) => existsSync(root))
    .map((root) => relativeTo(module.basedir, root));
  if (
    environment !== undefined &&
    (yield* structureSteps(
      {
        structure: path.join(reportDir, 'structure.json'),
        classes: path.join(reportDir, 'classes.json'),
        projectDir: module.basedir,
        roots,
      },
      environment,
    ))
  ) {
    return;
  }
  runStructureWithJdk(options, roots);
}

export function runStructure(options: MetricsOptions): void {
  runSteps(structureTask(options));
}

function runStructureWithJdk(options: MetricsOptions, roots: readonly string[]): void {
  const { module, reportDir, environment = {}, spawn, timeoutMs } = options;
  skipWithoutJdk({ reportDir, file: STRUCTURE_SKIPPED }, () => {
    const { java } = structureJava({
      level: sourceLevel(module.compiler),
      spawn,
      environment,
    });
    const classes = compiledProgram({
      tool: STRUCTURE_TOOL,
      name: 'structure-metrics',
      sources: [
        path.join(GRADLE_DIRECTORY, 'StructureMetrics.java'),
        ...programSources(path.join(GRADLE_DIRECTORY, 'structure'), { recursive: true }),
      ],
      version: '1',
      libraries: [],
      cwd: module.basedir,
      java,
      spawn,
      timeoutMs,
    });
    runJava({
      java,
      tool: STRUCTURE_TOOL,
      classpath: [classes],
      mainClass: 'StructureMetrics',
      args: [
        path.join(reportDir, 'structure.json'),
        path.join(reportDir, 'classes.json'),
        module.basedir,
        ...roots,
      ],
      cwd: module.basedir,
      accept: (result) => result.status === 0,
      spawn,
      timeoutMs,
    });
  });
}

function testClassFolders({ sets, testOutputDirectory }: MavenModule): readonly string[] {
  return sets?.filter((set) => set.test).map((set) => set.classDirectory) ?? [testOutputDirectory];
}

export function runJdeps({
  module,
  reportDir,
  spawn,
}: Pick<ModuleTools, 'module' | 'reportDir' | 'spawn'>): void {
  writeJdepsReports({
    command: javaCommand('jdeps'),
    cwd: module.basedir,
    mainDirectories: [module.outputDirectory],
    testDirectories: testClassFolders(module),
    reportDir,
    spawn,
  });
}
