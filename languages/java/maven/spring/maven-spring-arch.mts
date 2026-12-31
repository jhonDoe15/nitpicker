import { existsSync, rmSync } from 'node:fs';
import path from 'node:path';
import type { JavaEnvironment } from '../../adapters/typed/java-values.mts';
import type { Classpaths } from '../typed/maven-values.mts';
import { springArchSteps } from '../../builds/spring-arch/spring-arch-engine.mts';
import type { EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import {
  mainClassFolders,
  testClassFolders,
  type WithAnsweredSets,
} from '../compile-sets/answered-sets.mts';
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
type ClassFolders = WithAnsweredSets & {
  readonly outputDirectory: string;
  readonly testOutputDirectory: string;
};

function existing(entries: readonly string[]): string[] {
  return entries.filter((entry) => existsSync(entry));
}

function* ranOnEngine(options: ArchOptions, output: string): EngineSteps<boolean> {
  const { module, classpaths, springRoles, environment } = options;
  const { basedir } = module;
  const main = existing(mainClassFolders(module));
  const unitTests = existing(testClassFolders(module, (set) => set.name === 'test'));
  const otherTests = existing(testClassFolders(module)).filter(
    (folder) => !unitTests.includes(folder),
  );
  const plan = {
    output,
    main,
    unitTests,
    otherTests,
    classpath: [
      ...new Set(
        existing([
          ...main,
          ...unitTests,
          ...otherTests,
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
