import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';
import { engineReadsJdk, findEngine } from '../../../../shared/engine/engine-binary.mts';
import {
  runEngineSync,
  type EngineEnvironment,
  type EngineHooks,
} from '../../../../shared/engine/engine-run.mts';

export type SpringArchEnginePlan = {
  readonly output: string;
  readonly main: readonly string[];
  readonly unitTests: readonly string[];
  readonly otherTests: readonly string[];
  readonly classpath: readonly string[];
  readonly roles: string | undefined;
  readonly javaHome: string;
  readonly timeoutMs?: number | undefined;
};

export const SPRING_ARCH_ENGINE_LOG = 'spring-arch-engine-log.txt';
const ENGINE_USED = 'the engine ran the Spring architecture rules\n';

export function springArchEnginePlanOf(plan: unknown): SpringArchEnginePlan {
  const roles = fieldOf(plan, 'roles');
  return {
    output: String(fieldOf(plan, 'output')),
    main: textsOf(fieldOf(plan, 'main')),
    unitTests: textsOf(fieldOf(plan, 'unitTests')),
    otherTests: textsOf(fieldOf(plan, 'otherTests')),
    classpath: textsOf(fieldOf(plan, 'classpath')),
    roles: typeof roles === 'string' && roles !== '' ? roles : undefined,
    javaHome: String(fieldOf(plan, 'javaHome')),
  };
}

function leftToArchUnit(
  plan: SpringArchEnginePlan,
  reason: string,
  log: EngineHooks['log'],
): boolean {
  rmSync(plan.output, { force: true });
  writeFileSync(
    path.join(path.dirname(plan.output), SPRING_ARCH_ENGINE_LOG),
    `ArchUnit runs: ${reason}\n`,
  );
  log?.write(
    `nitpicker: the engine did not run the Spring architecture rules, ArchUnit runs them: ${reason}\n`,
  );
  return false;
}

/**
 * Lets the engine write spring-arch.json for a module, as ArchRules would. Returns false, with no
 * report left behind, when the engine is off, cannot read the JDK, or fails, so the caller runs
 * ArchRules on ArchUnit instead.
 */
export function springArchOnEngine(
  plan: SpringArchEnginePlan,
  environment: EngineEnvironment,
  { run = (argumentList, options) => runEngineSync(argumentList, options), log }: EngineHooks = {},
): boolean {
  const directory = path.dirname(plan.output);
  rmSync(plan.output, { force: true });
  rmSync(path.join(directory, SPRING_ARCH_ENGINE_LOG), { force: true });
  const binary = findEngine(environment);
  if (binary === undefined) {
    return false;
  }
  if (!engineReadsJdk(plan.javaHome)) {
    return leftToArchUnit(plan, `no jmods or lib/modules under ${plan.javaHome}`, log);
  }
  const ran = runInScratch(plan, environment, { binary, run });
  const { status, stderr } = ran;
  if (status !== 0 || !existsSync(plan.output)) {
    return leftToArchUnit(plan, stderr.trim() || `exit status ${String(status)}`, log);
  }
  writeFileSync(path.join(directory, SPRING_ARCH_ENGINE_LOG), ENGINE_USED);
  return true;
}

function runInScratch(
  plan: SpringArchEnginePlan,
  environment: EngineEnvironment,
  { binary, run }: { readonly binary: string; readonly run: NonNullable<EngineHooks['run']> },
): ReturnType<NonNullable<EngineHooks['run']>> {
  const scratch = mkdtempSync(path.join(tmpdir(), 'nitpicker-spring-arch-'));
  const classpath = path.join(scratch, 'classpath.txt');
  writeFileSync(classpath, plan.classpath.map((entry) => `${entry}\n`).join(''));
  try {
    return run(
      [
        'spring-arch',
        plan.output,
        plan.main.join(path.delimiter),
        plan.unitTests.join(path.delimiter),
        plan.otherTests.join(path.delimiter),
        '--classpath',
        classpath,
        ...(plan.roles === undefined ? [] : ['--roles', plan.roles]),
      ],
      {
        binary,
        timeoutMs: plan.timeoutMs,
        environment: { ...environment, NITPICKER_JDK: plan.javaHome },
      },
    );
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}
