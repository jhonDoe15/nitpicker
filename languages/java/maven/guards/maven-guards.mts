import { existsSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { GRADLE_DIRECTORY } from '../../catalog/java-build.mts';
import { javaCommand } from '../maven-command.mts';
import { runJava } from '../programs/java-command.mts';
import { javaFiles } from '../maven-lint.mts';
import { classFiles } from '../../builds/class-file/class-file.mts';
import { runPermits } from '../../builds/classes/class-permits.mts';
import { runJavacLint } from '../../builds/lint/javac-lint-runner.mts';
import { runDependencies } from './maven-dependencies.mts';
import { runCpd } from './maven-pmd.mts';
import { guardCompiler } from '../errorprone/maven-compiler.mts';
import { processorPath } from '../errorprone/maven-errorprone.mts';
import { toolCommand } from '../../builds/tools/tool-commands.mts';
import {
  FORBIDDEN_ENGINE_LOG,
  forbiddenApisOnEngine,
} from '../../builds/forbidden/forbidden-engine.mts';
import { jdkHome } from '../programs/jdk-home.mts';
import { type CompilerSettings, compilerOf } from '../compile-sets/compiler-types.mts';
import type { GuardRun } from '../typed/module-run.mts';
import { mainClassFolders } from '../compile-sets/answered-sets.mts';
import { answeredLint } from './answered-lint.mts';
import { walkedRoots } from '../generated/walked-roots.mts';
import { reportsFrom } from '../paths/module-paths.mts';

type LintRun = Pick<GuardRun, 'module' | 'classpaths' | 'tools' | 'project' | 'spawn'>;

const FORBIDDEN_APIS = 'forbiddenapis';

function runForbiddenApis(run: GuardRun): void {
  const { module, reportDir, environment } = run;
  const report = path.join(reportDir, 'forbidden-apis.txt');
  rmSync(report, { force: true });
  rmSync(path.join(reportDir, FORBIDDEN_ENGINE_LOG), { force: true });
  const classDirectories = mainClassFolders(module).filter((folder) => existsSync(folder));
  if (classDirectories.every((folder) => classFiles(folder).length === 0)) {
    return;
  }
  const libraries = run.classpaths.mainCompile.filter((entry) => existsSync(entry));
  const signatures = path.join(GRADLE_DIRECTORY, 'rules/forbidden-apis.txt');
  const plan = {
    report,
    classDirectories,
    libraries,
    signatures,
    javaHome: jdkHome(environment),
  };
  if (forbiddenApisOnEngine(plan, environment)) {
    return;
  }
  const command = toolCommand(FORBIDDEN_APIS, {
    classDirectories,
    libraries,
    signatures,
  });
  const result = runJava({
    java: javaCommand('java', environment),
    tool: FORBIDDEN_APIS,
    classpath: run.tools[FORBIDDEN_APIS],
    mainClass: 'de.thetaphi.forbiddenapis.cli.CliMain',
    args: command.args,
    cwd: module.basedir,
    accept: ({ status }) => command.accepts(status),
    spawn: run.spawn,
  });
  writeFileSync(report, `${result.stdout}${result.stderr}`);
}

export function lintPlan(run: LintRun): Readonly<Record<string, unknown>> {
  const { module, tools, spawn } = run;
  const compiler = compilerOf(module.compiler);
  const lintDirectory = path.join(module.buildDirectory, 'nitpicker-lint');
  const classpath = run.classpaths.mainCompile;
  return {
    root: run.project.projectRoot,
    basedir: module.basedir,
    reportRoot: reportsFrom(module),
    sources: javaFiles(walkedRoots(module, module.sourceRoots)),
    generatedSources: [path.join(module.buildDirectory, 'generated-sources/annotations')],
    classDirectory: module.outputDirectory,
    classpath,
    processorPath: processorPath(classpath, compiler, tools),
    javac: javaCommand('javac'),
    compiler: guardCompiler(compiler),
    workDirectory: path.join(lintDirectory, 'work'),
    cacheDirectory: lintDirectory,
    spawn,
    tests: [testLintPlan(run, compiler)],
    ...answeredLint(module),
  };
}

function testLintPlan(
  { module, classpaths, tools }: LintRun,
  compiler: CompilerSettings,
): Readonly<Record<string, unknown>> {
  const classpath = classpaths.testCompile;
  const ownSettings = Object.entries(compiler.test ?? {}).filter(
    ([, value]) => value !== undefined,
  );
  return {
    name: 'test',
    sources: javaFiles(walkedRoots(module, module.testSourceRoots)),
    generatedSources: [path.join(module.buildDirectory, 'generated-test-sources/test-annotations')],
    classDirectory: module.testOutputDirectory,
    classpath: [module.outputDirectory, ...classpath],
    processorPath: processorPath(classpath, compiler, tools),
    compiler: guardCompiler({ ...compiler, ...Object.fromEntries(ownSettings) }),
  };
}

export function runGuards(run: GuardRun): void {
  const { module, reportDir, classpaths, project } = run;
  runJavacLint(lintPlan(run), {
    reportDir,
    baselineRoot: project.baselineRoot,
    engine: { environment: run.environment, log: () => undefined },
  });
  runForbiddenApis(run);
  if (!run.engineFamilies) {
    runCpd(run);
  }
  runDependencies({
    module,
    reportDir,
    resolved: classpaths.dependencies,
    reactor: project.reactor,
  });
  runPermits({ classDirectories: mainClassFolders(module), reportDir });
}
