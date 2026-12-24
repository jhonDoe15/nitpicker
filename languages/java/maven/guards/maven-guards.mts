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
import { callUntyped } from '../../adapters/typed/java-values.mts';
import { fieldOf, fieldsOf, listOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { type MavenModule, mavenModuleOf } from '../typed/maven-values.mts';
import { walkedRoots } from '../generated/walked-roots.mts';

type GuardContext = Readonly<Record<string, unknown>> & { readonly reportDir: string };

const FORBIDDEN_APIS = 'forbiddenapis';

function outputOf(module: MavenModule): string {
  return textOf(module['outputDirectory']);
}

function mainCompileOf(context: GuardContext): string[] {
  return textsOf(fieldOf(context['classpaths'], 'mainCompile'));
}

function runForbiddenApis(context: GuardContext): void {
  const module = mavenModuleOf(context['module']);
  const report = path.join(context.reportDir, 'forbidden-apis.txt');
  rmSync(report, { force: true });
  rmSync(path.join(context.reportDir, FORBIDDEN_ENGINE_LOG), { force: true });
  if (listOf(classFiles(outputOf(module))).length === 0) {
    return;
  }
  const libraries = mainCompileOf(context).filter((entry) => existsSync(entry));
  const signatures = path.join(GRADLE_DIRECTORY, 'rules/forbidden-apis.txt');
  const environment = engineEnvironment(context);
  const plan = {
    report,
    classDirectories: [outputOf(module)],
    libraries,
    signatures,
    javaHome: jdkHome(environment),
  };
  if (forbiddenApisOnEngine(plan, environment)) {
    return;
  }
  const command = callUntyped(toolCommand, FORBIDDEN_APIS, {
    classDirectories: [outputOf(module)],
    libraries,
    signatures,
  });
  const result = callUntyped(runJava, {
    tool: FORBIDDEN_APIS,
    classpath: fieldOf(context['tools'], FORBIDDEN_APIS),
    mainClass: 'de.thetaphi.forbiddenapis.cli.CliMain',
    args: fieldOf(command, 'args'),
    cwd: module.basedir,
    accept: (run: unknown) => callUntyped(fieldOf(command, 'accepts'), fieldOf(run, 'status')),
    spawn: context['spawn'],
  });
  writeFileSync(report, `${textOf(fieldOf(result, 'stdout'))}${textOf(fieldOf(result, 'stderr'))}`);
}

export function lintPlan(
  context: GuardContext,
  projectRoot: unknown,
): Readonly<Record<string, unknown>> {
  const module = mavenModuleOf(context['module']);
  const lintDirectory = path.join(module.buildDirectory, 'nitpicker-lint');
  const classpath = mainCompileOf(context);
  return {
    root: projectRoot,
    basedir: module.basedir,
    reportRoot: module.basedir,
    sources: javaFiles(walkedRoots(module, textsOf(module['sourceRoots']))),
    generatedSources: [path.join(module.buildDirectory, 'generated-sources/annotations')],
    classDirectory: module['outputDirectory'],
    classpath,
    processorPath: callUntyped(processorPath, classpath, module['compiler'], context['tools']),
    javac: javaCommand('javac'),
    compiler: callUntyped(guardCompiler, module['compiler']),
    workDirectory: path.join(lintDirectory, 'work'),
    cacheDirectory: lintDirectory,
    spawn: context['spawn'],
    test: testLintPlan(context, module),
  };
}

function testLintPlan(
  context: GuardContext,
  module: MavenModule,
): Readonly<Record<string, unknown>> {
  const classpath = textsOf(fieldOf(context['classpaths'], 'testCompile'));
  const compiler = module['compiler'];
  return {
    sources: javaFiles(walkedRoots(module, textsOf(module['testSourceRoots']))),
    generatedSources: [path.join(module.buildDirectory, 'generated-test-sources/test-annotations')],
    classDirectory: module['testOutputDirectory'],
    classpath: [module['outputDirectory'], ...classpath],
    processorPath: callUntyped(processorPath, classpath, compiler, context['tools']),
    compiler: callUntyped(guardCompiler, {
      ...fieldsOf(compiler),
      ...fieldsOf(fieldOf(compiler, 'test')),
    }),
  };
}

function engineEnvironment(context: GuardContext): Readonly<Record<string, string | undefined>> {
  return Object.fromEntries(
    Object.entries(fieldsOf(context['environment'])).map(([name, value]) => [
      name,
      typeof value === 'string' ? value : undefined,
    ]),
  );
}

export function runGuards(context: GuardContext, project: unknown): void {
  const reportDir = context.reportDir;
  callUntyped(runJavacLint, lintPlan(context, fieldOf(project, 'projectRoot')), {
    reportDir,
    baselineRoot: fieldOf(project, 'baselineRoot'),
    engine: { environment: engineEnvironment(context), log: () => undefined },
  });
  runForbiddenApis(context);
  if (context['engineFamilies'] !== true) {
    callUntyped(runCpd, context);
  }
  callUntyped(runDependencies, { ...context, reactor: fieldOf(project, 'reactor') });
  runPermits({ classDirectories: [fieldOf(context['module'], 'outputDirectory')], reportDir });
}
