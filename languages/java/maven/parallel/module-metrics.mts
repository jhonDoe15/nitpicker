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
import { callUntyped } from '../../adapters/typed/java-values.mts';
import { fieldOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { lintedRoots } from '../generated/walked-roots.mts';
import { mavenModuleOf } from '../typed/maven-values.mts';
import { environmentOf } from '../../builds/cpd/cpd-engine.mts';
import { structureSteps } from '../../builds/structure/structure-engine.mts';
import { runSteps, type EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';

const STRUCTURE_TOOL = 'StructureMetrics';

type MetricsOptions = Readonly<Record<string, unknown>> & { readonly reportDir: string };

export function* structureTask(options: MetricsOptions): EngineSteps<void> {
  const module = mavenModuleOf(options['module']);
  const roots = lintedRoots(module, textsOf(module['sourceRoots']), options['configs'])
    .filter((root) => existsSync(root))
    .map((root) => textOf(relativeTo(module.basedir, root)));
  const environment = options['environment'];
  if (
    environment !== undefined &&
    (yield* structureSteps(
      {
        structure: path.join(options.reportDir, 'structure.json'),
        classes: path.join(options.reportDir, 'classes.json'),
        projectDir: module.basedir,
        roots,
      },
      environmentOf(environment),
    ))
  ) {
    return;
  }
  runStructureWithJdk(options, module, roots);
}

export function runStructure(options: MetricsOptions): void {
  runSteps(structureTask(options));
}

function runStructureWithJdk(
  options: MetricsOptions,
  module: ReturnType<typeof mavenModuleOf>,
  roots: readonly string[],
): void {
  callUntyped(skipWithoutJdk, { reportDir: options.reportDir, file: STRUCTURE_SKIPPED }, () => {
    const jdk = callUntyped(structureJava, {
      level: callUntyped(sourceLevel, module['compiler']),
      spawn: options['spawn'],
      environment: options['environment'],
    });
    const java = textOf(fieldOf(jdk, 'java'));
    const classes = callUntyped(compiledProgram, {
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
      spawn: options['spawn'],
      timeoutMs: options['timeoutMs'],
    });
    callUntyped(runJava, {
      java,
      tool: STRUCTURE_TOOL,
      classpath: [textOf(classes)],
      mainClass: 'StructureMetrics',
      args: [
        path.join(options.reportDir, 'structure.json'),
        path.join(options.reportDir, 'classes.json'),
        module.basedir,
        ...roots,
      ],
      cwd: module.basedir,
      accept: (result: unknown) => fieldOf(result, 'status') === 0,
      spawn: options['spawn'],
      timeoutMs: options['timeoutMs'],
    });
  });
}

export function runJdeps(options: MetricsOptions): void {
  const module = mavenModuleOf(options['module']);
  callUntyped(writeJdepsReports, {
    command: textOf(javaCommand('jdeps')),
    cwd: module.basedir,
    mainDirectory: module['outputDirectory'],
    testDirectory: module['testOutputDirectory'],
    reportDir: options.reportDir,
    spawn: options['spawn'],
  });
}
