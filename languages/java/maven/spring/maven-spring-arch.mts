import { existsSync, rmSync } from 'node:fs';
import path from 'node:path';
import { fieldOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { environmentOf } from '../../builds/cpd/cpd-engine.mts';
import { springArchSteps } from '../../builds/spring-arch/spring-arch-engine.mts';
import { runSteps, type EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import { jdkHome } from '../programs/jdk-home.mts';

type ArchOptions = Readonly<Record<string, unknown>> & { readonly reportDir: string };

const OUTPUT_DIRECTORY = 'outputDirectory';
const TEST_OUTPUT_DIRECTORY = 'testOutputDirectory';
const BASEDIR = 'basedir';

function existing(entries: readonly string[]): string[] {
  return entries.filter((entry) => existsSync(entry));
}

function projectPathOf(module: unknown, classpaths: unknown): string[] {
  return existing([
    textOf(fieldOf(module, OUTPUT_DIRECTORY)),
    textOf(fieldOf(module, TEST_OUTPUT_DIRECTORY)),
    ...textsOf(fieldOf(classpaths, 'mainCompile')),
    ...textsOf(fieldOf(classpaths, 'testCompile')),
  ]);
}

function* ranOnEngine(options: ArchOptions, output: string): EngineSteps<boolean> {
  const { module, classpaths, springRoles } = options;
  const environment = environmentOf(options['environment']);
  const basedir = textOf(fieldOf(module, BASEDIR));
  const plan = {
    output,
    main: existing([textOf(fieldOf(module, OUTPUT_DIRECTORY))]),
    unitTests: existing([textOf(fieldOf(module, TEST_OUTPUT_DIRECTORY))]),
    otherTests: [],
    classpath: [...new Set(projectPathOf(module, classpaths))],
    roles: springRoles === undefined ? undefined : path.resolve(basedir, textOf(springRoles)),
    javaHome: jdkHome(environment),
    timeoutMs: typeof options['timeoutMs'] === 'number' ? options['timeoutMs'] : undefined,
  };
  return yield* springArchSteps(plan, environment);
}

export function runSpringArch(options: ArchOptions): void {
  runSteps(springArchTask(options));
}

export function* springArchTask(options: ArchOptions): EngineSteps<void> {
  if (options['archRules'] !== true) {
    return;
  }
  const output = path.join(options.reportDir, 'spring-arch.json');
  rmSync(output, { force: true });
  yield* ranOnEngine(options, output);
}
