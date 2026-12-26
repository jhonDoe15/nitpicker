import { existsSync, rmSync } from 'node:fs';
import path from 'node:path';
import type { JavaEnvironment } from '../../adapters/typed/java-values.mts';
import type { Classpaths } from '../typed/maven-values.mts';
import { springArchSteps } from '../../builds/spring-arch/spring-arch-engine.mts';
import type { EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import { jdkHome } from '../programs/jdk-home.mts';

type ArchOptions = {
  readonly module: { readonly basedir: string } & ClassFolders;
  readonly reportDir: string;
  readonly classpaths: Pick<Classpaths, 'mainCompile' | 'testCompile'>;
  readonly springArch: boolean;
  readonly springRoles: string | undefined;
  readonly environment: JavaEnvironment;
  readonly timeoutMs?: number | undefined;
};
type ClassFolders = { readonly outputDirectory: string; readonly testOutputDirectory: string };

function existing(entries: readonly string[]): string[] {
  return entries.filter((entry) => existsSync(entry));
}

function* ranOnEngine(options: ArchOptions, output: string): EngineSteps<boolean> {
  const { module, classpaths, springRoles, environment } = options;
  const { basedir, outputDirectory, testOutputDirectory } = module;
  const plan = {
    output,
    main: existing([outputDirectory]),
    unitTests: existing([testOutputDirectory]),
    otherTests: [],
    classpath: [
      ...new Set(
        existing([
          outputDirectory,
          testOutputDirectory,
          ...classpaths.mainCompile,
          ...classpaths.testCompile,
        ]),
      ),
    ],
    roles: springRoles === undefined ? undefined : path.resolve(basedir, springRoles),
    javaHome: jdkHome(environment),
    timeoutMs: options.timeoutMs,
  };
  return yield* springArchSteps(plan, environment);
}

export function* springArchTask(options: ArchOptions): EngineSteps<void> {
  if (!options.springArch) {
    return;
  }
  const output = path.join(options.reportDir, 'spring-arch.json');
  rmSync(output, { force: true });
  yield* ranOnEngine(options, output);
}
