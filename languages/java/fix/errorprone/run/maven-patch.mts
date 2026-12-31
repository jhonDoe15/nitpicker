import { mkdirSync, mkdtempSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fixSpawn } from '../../../../../core/fix/tool-steps/commands/fix-command.mts';
import { readPinnedTools } from '../../../catalog/java-build.mts';
import {
  moduleClasspaths,
  parseDependencyList,
} from '../../../maven/configuration/maven-classpaths.mts';
import { compilerOf } from '../../../maven/compile-sets/compiler-types.mts';
import { readEffectivePom } from '../../../maven/configuration/effective-pom.mts';
import { runErrorProne, processorTool } from '../../../maven/errorprone/maven-errorprone.mts';
import {
  dependencyFile,
  dependencyListArguments,
  PROJECT_CHECKS_OFF,
} from '../../../maven/quick/maven-build-arguments.mts';
import {
  threadArguments,
  withSequentialRetry,
} from '../../../maven/quick/parallel/parallel-build.mts';
import { runMaven } from '../../../maven/maven-command.mts';
import { readReactor } from '../../../maven/maven-project.mts';
import { resolveToolSet, toolDependencies } from '../../../maven/maven-tools.mts';
import type { JavaSpawn } from '../../../adapters/typed/java-values.mts';
import type {
  MavenModule,
  ResolvedClasspaths,
  ToolClasspathLists,
} from '../../../maven/typed/maven-values.mts';
import { configuredTool } from '../../tools/tool-classpath.mts';
import { type PatchRoots, type PatchRun, patchFlags } from './gradle-patch.mts';

type MavenRun = {
  readonly projectRoot: string;
  readonly maven: string | undefined;
  readonly spawn: JavaSpawn;
  readonly work: string;
  readonly environment: Readonly<Record<string, string | undefined>>;
};

function classpathsOf(work: string, module: MavenModule): ResolvedClasspaths {
  const dependencies = parseDependencyList(readFileSync(dependencyFile(work, module), 'utf8'));
  return { ...moduleClasspaths(module, dependencies), dependencies };
}

function compileProject(
  { projectRoot, maven, spawn, work, environment }: MavenRun,
  reactor: readonly MavenModule[],
): void {
  withSequentialRetry(threadArguments({ projectRoot, reactor, environment }), {
    work,
    build: (threads) => {
      runMaven({
        projectRoot,
        maven,
        spawn,
        length: 'short',
        args: [
          ...threads,
          '--quiet',
          'test-compile',
          ...dependencyListArguments(work),
          ...PROJECT_CHECKS_OFF,
        ],
      });
    },
  });
}

function toolsFor(run: MavenRun, modules: readonly MavenModule[]): ToolClasspathLists {
  const extraTools = modules.flatMap(({ compiler }) => processorTool(compilerOf(compiler)) ?? []);
  const all = toolDependencies(readPinnedTools(), [], extraTools);
  const wanted = new Set(['errorprone', ...extraTools.map(({ name }) => name)]);
  return resolveToolSet({
    projectRoot: run.projectRoot,
    maven: run.maven,
    spawn: run.spawn,
    environment: run.environment,
    tools: Object.fromEntries(Object.entries(all).filter(([name]) => wanted.has(name))),
  });
}

export function runMavenPatch({
  projectRoot,
  environment = {},
  executeFixCommand,
  work,
  flags,
  checks,
}: PatchRun): PatchRoots {
  const spawn = fixSpawn({ operation: 'error-prone-patch', executeFixCommand });
  const run = {
    projectRoot,
    maven: configuredTool(environment, 'NITPICKER_MAVEN'),
    spawn,
    work,
    environment,
  };
  const patchRoot = path.join(work, 'patches');
  const reportRoot = path.join(work, 'reports');
  mkdirSync(patchRoot, { recursive: true });
  const reactor = readReactor(projectRoot, readEffectivePom(run));
  const modules = reactor.filter(({ packaging }) => packaging !== 'pom');
  compileProject(run, reactor);
  const tools = toolsFor(run, modules);
  mkdirSync(reportRoot, { recursive: true });
  const configs = { errorprone: { arguments: [...flags, ...patchFlags({ checks, patchRoot })] } };
  for (const module of modules) {
    runErrorProne({
      module,
      reportDir: mkdtempSync(`${reportRoot}${path.sep}module-`),
      tools,
      classpaths: classpathsOf(work, module),
      configs,
      spawn,
      environment,
    });
  }
  return { patchRoot, reportRoot };
}
