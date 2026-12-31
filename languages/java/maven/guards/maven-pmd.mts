import { existsSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runJava } from '../programs/java-command.mts';
import { compiledProgram } from '../programs/helper-programs.mts';
import { toolCommand } from '../../builds/tools/tool-commands.mts';
import { fieldOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { lintedRoots } from '../generated/walked-roots.mts';
import type { JavaEnvironment } from '../../adapters/typed/java-values.mts';
import type { PinnedTools } from '../../catalog/java-build.mts';
import type { GeneratedLocation } from '../generated/generated-roots.mts';
import type { MavenModule } from '../typed/maven-values.mts';
import type { ModuleTools } from '../typed/module-run.mts';
import { cpdSteps } from '../../builds/cpd/cpd-engine.mts';
import { runSteps, type EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';

type CpdOptions = Pick<ModuleTools, 'reportDir' | 'tools' | 'spawn'> & {
  readonly module: Pick<MavenModule, 'answered' | 'basedir' | 'sourceRoots' | 'testSourceRoots'> &
    GeneratedLocation;
  readonly pinned: PinnedTools;
  readonly configs: unknown;
  readonly environment?: JavaEnvironment | undefined;
};
type CpdCommand = ReturnType<typeof toolCommand>;
type CpdResult = {
  readonly status?: ReturnType<typeof runJava>['status'] | undefined;
  readonly signal?: unknown;
  readonly stderr: unknown;
};

const CPD_TOOL = 'PMD CPD';
const CPD_REPORT = 'cpd.xml';
const CPD_FAILURE = 'cpd-failed.txt';
const CPD_SKIPPED = 'cpd-skipped.txt';

export { runPmd } from '../maven-lint.mts';

function launchCpd(options: CpdOptions, command: CpdCommand): CpdResult {
  const { module, tools, pinned, spawn } = options;
  const launcher = textOf(command.launcher);
  const libraries = textsOf(tools['pmd']);
  const cwd = module.basedir;
  try {
    const classes = compiledProgram({
      tool: CPD_TOOL,
      name: 'cpd-report',
      sources: [launcher],
      version: String(pinned['pmd']),
      libraries,
      cwd,
      spawn,
    });
    return runJava({
      tool: CPD_TOOL,
      classpath: [classes, ...libraries],
      mainClass: path.basename(launcher, '.java'),
      args: command.args,
      cwd,
      spawn,
    });
  } catch (error) {
    return {
      signal: fieldOf(error, 'code') ?? fieldOf(error, 'name'),
      stderr: fieldOf(error, 'message'),
    };
  }
}

function removeStale(files: readonly string[]): void {
  for (const stale of files) {
    rmSync(stale, { force: true });
  }
}

function cpdDirectories({ module, configs }: CpdOptions): string[] {
  const written = module.answered?.writtenFolders ?? [
    ...module.sourceRoots,
    ...module.testSourceRoots,
  ];
  return lintedRoots(module, written, configs).filter((root) => existsSync(root));
}

export function* cpdTask(options: CpdOptions): EngineSteps<void> {
  const { reportDir, environment } = options;
  const report = path.join(reportDir, CPD_REPORT);
  const failure = path.join(reportDir, CPD_FAILURE);
  removeStale([report, failure, path.join(reportDir, CPD_SKIPPED)]);
  const directories = cpdDirectories(options);
  if (directories.length === 0) {
    return;
  }
  if (environment !== undefined && (yield* cpdSteps({ report, directories }, environment))) {
    return;
  }
  runCpdTool(options, { report, failure, directories });
}

export function runCpd(options: CpdOptions): void {
  runSteps(cpdTask(options));
}

function runCpdTool(
  options: CpdOptions,
  { report, failure, directories }: { report: string; failure: string; directories: string[] },
): void {
  const command = toolCommand('cpd', { report, directories });
  const result = launchCpd(options, command);
  if (!command.accepts(result.status)) {
    rmSync(report, { force: true });
    const outcome = result.status ?? result.signal;
    writeFileSync(failure, `${textOf(outcome)}\n${textOf(result.stderr)}`);
  }
}
