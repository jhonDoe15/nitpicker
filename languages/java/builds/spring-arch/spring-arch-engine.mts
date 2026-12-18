import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';
import { engineReadsJdk, findEngine } from '../../../../shared/engine/engine-binary.mts';
import { runSteps, type EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import {
  type EngineEnvironment,
  type EngineHooks,
  type EngineLog,
  type EngineRun,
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
  log: EngineLog | undefined,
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
 * The engine's part of the Spring architecture rules as steps (see `runSteps`): ends true once the engine wrote
 * spring-arch.json for a module, as ArchRules would, false, with no report left behind, when the engine is off,
 * cannot read the JDK, or fails, so the caller runs ArchRules on ArchUnit instead.
 */
export function* springArchSteps(
  plan: SpringArchEnginePlan,
  environment: EngineEnvironment,
  log?: EngineLog,
): EngineSteps<boolean> {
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
  const scratch = mkdtempSync(path.join(tmpdir(), 'nitpicker-spring-arch-'));
  const classpath = path.join(scratch, 'classpath.txt');
  writeFileSync(classpath, plan.classpath.map((entry) => `${entry}\n`).join(''));
  let ran: EngineRun;
  try {
    ran = yield {
      argumentList: [
        'spring-arch',
        plan.output,
        plan.main.join(path.delimiter),
        plan.unitTests.join(path.delimiter),
        plan.otherTests.join(path.delimiter),
        '--classpath',
        classpath,
        ...(plan.roles === undefined ? [] : ['--roles', plan.roles]),
        ...['--jdk', plan.javaHome],
      ],
      binary,
      environment,
      timeoutMs: plan.timeoutMs,
    };
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
  const { status, stderr } = ran;
  if (status !== 0 || !existsSync(plan.output)) {
    return leftToArchUnit(plan, stderr.trim() || `exit status ${String(status)}`, log);
  }
  writeFileSync(path.join(directory, SPRING_ARCH_ENGINE_LOG), ENGINE_USED);
  return true;
}

/** `springArchSteps` run on their own. */
export function springArchOnEngine(
  plan: SpringArchEnginePlan,
  environment: EngineEnvironment,
  { run, log }: EngineHooks = {},
): boolean {
  return runSteps(springArchSteps(plan, environment, log), run);
}
