import { spawnSync } from 'node:child_process';
import { existsSync, rmSync } from 'node:fs';
import path from 'node:path';
import { GRADLE_DIRECTORY } from '../../catalog/java-build.mts';
import { runJava } from '../maven-command.mts';
import { compiledProgram, programSources } from '../programs/helper-programs.mts';
import { callUntyped } from '../../adapters/typed/java-values.mts';
import { fieldOf, textOf, textsOf } from '../../../../shared/values/readers.mts';
import { environmentOf } from '../../builds/cpd/cpd-engine.mts';
import { springArchSteps } from '../../builds/spring-arch/spring-arch-engine.mts';
import { runSteps, type EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import { jdkHome } from '../programs/jdk-home.mts';

type ArchOptions = Readonly<Record<string, unknown>> & { readonly reportDir: string };
type JavaRun = { readonly spawn: unknown; readonly timeoutMs: unknown };
type RuleRun = JavaRun & {
  readonly module: unknown;
  readonly classpaths: unknown;
  readonly libraries: readonly string[];
  readonly springRoles: unknown;
  readonly locations: { readonly classes: string; readonly output: string };
};

const ARCHUNIT = 'archunit';
const RULES_DIRECTORY = path.join(GRADLE_DIRECTORY, ARCHUNIT);
const TOOL = 'Spring architecture rules';
const ROLES_PROPERTY = 'nitpicker.spring.roles';
const OUTPUT_DIRECTORY = 'outputDirectory';
const TEST_OUTPUT_DIRECTORY = 'testOutputDirectory';
const BASEDIR = 'basedir';

function accepted(result: unknown): boolean {
  return fieldOf(result, 'status') === 0;
}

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

function runRules({
  module,
  classpaths,
  libraries,
  locations,
  springRoles,
  ...run
}: RuleRun): void {
  const outputDirectory = textOf(fieldOf(module, OUTPUT_DIRECTORY));
  const testOutputDirectory = textOf(fieldOf(module, TEST_OUTPUT_DIRECTORY));
  callUntyped(runJava, {
    tool: TOOL,
    classpath: [
      ...new Set([locations.classes, ...libraries, ...projectPathOf(module, classpaths)]),
    ],
    jvmArgs: springRoles === undefined ? [] : [`-D${ROLES_PROPERTY}=${textOf(springRoles)}`],
    mainClass: 'ArchRules',
    args: [locations.output, outputDirectory, testOutputDirectory],
    cwd: fieldOf(module, BASEDIR),
    ...run,
    accept: accepted,
  });
}

export function runSpringArch(options: ArchOptions): void {
  runSteps(springArchTask(options));
}

export function* springArchTask(options: ArchOptions): EngineSteps<void> {
  const { module, tools, classpaths, pinned, springRoles, timeoutMs } = options;
  if (options['archRules'] !== true) {
    return;
  }
  const spawn = options['spawn'] ?? spawnSync;
  const output = path.join(options.reportDir, 'spring-arch.json');
  rmSync(output, { force: true });
  if (yield* ranOnEngine(options, output)) {
    return;
  }
  const rules = options['rules'];
  const libraries = existing(textsOf(fieldOf(tools, ARCHUNIT)));
  const classes = textOf(
    callUntyped(compiledProgram, {
      tool: TOOL,
      name: 'spring-arch',
      sources: programSources(rules === undefined ? RULES_DIRECTORY : textOf(rules), {
        recursive: true,
      }),
      version: `${textOf(fieldOf(pinned, ARCHUNIT))}|${textOf(fieldOf(pinned, 'asm'))}`,
      libraries,
      cwd: fieldOf(module, BASEDIR),
      spawn,
      timeoutMs,
      environment: options['environment'],
    }),
  );
  runRules({
    module,
    classpaths,
    libraries,
    springRoles,
    locations: { classes, output },
    spawn,
    timeoutMs,
  });
}
