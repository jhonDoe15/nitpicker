import { existsSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../../shared/processes/run-folder/run-folder.mts';
import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';
import { engineReadsJdk, findEngine } from '../../../../shared/engine/engine-binary.mts';
import { runSteps, type EngineSteps } from '../../../../shared/engine/module/engine-steps.mts';
import {
  type EngineEnvironment,
  type EngineHooks,
  type EngineLog,
  type EngineRun,
} from '../../../../shared/engine/engine-run.mts';
import {
  clearEngineNotice,
  NO_ENGINE_REASON,
  noJdkReason,
  noticeFor,
  writeEngineNotice,
} from '../../../../shared/engine/notices/engine-notices.mts';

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

const SPRING_ARCH_STEP = {
  step: 'spring-arch',
  tool: 'archunit',
  label: 'ArchUnit',
  unchecked: 'The Spring architecture rules',
};
const EMPTY_REPORT = '{"root":"","violations":[]}\n';

function notChecked(
  plan: SpringArchEnginePlan,
  { reason, failed }: { readonly reason: string; readonly failed: boolean },
  log: EngineLog | undefined,
): true {
  const directory = path.dirname(plan.output);
  writeFileSync(plan.output, EMPTY_REPORT);
  writeFileSync(path.join(directory, SPRING_ARCH_ENGINE_LOG), `not checked: ${reason}\n`);
  writeEngineNotice(directory, noticeFor(SPRING_ARCH_STEP, reason, failed));
  log?.write(
    `nitpicker: the engine did not run the Spring architecture rules, and ArchUnit does not run them: ${reason}\n`,
  );
  return true;
}

function* engineCall(
  plan: SpringArchEnginePlan,
  { binary, environment }: { binary: string; environment: EngineEnvironment },
): EngineSteps<EngineRun> {
  const scratch = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-spring-arch-'));
  const classpath = path.join(scratch, 'classpath.txt');
  writeFileSync(classpath, plan.classpath.map((entry) => `${entry}\n`).join(''));
  try {
    return yield {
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
}

function engineFailure({ status, stderr }: Pick<EngineRun, 'status' | 'stderr'>): string {
  const why = stderr.trim() === '' ? `exit status ${String(status)}` : stderr.trim();
  return `the engine failed: ${why}`;
}

/**
 * The engine's part of the Spring architecture rules as steps (see `runSteps`): ends true once spring-arch.json is
 * written for a module, by the engine as ArchRules would, or empty with a notice when the engine is off, cannot
 * read the JDK, or fails. ArchRules on ArchUnit no longer runs in its place.
 */
export function* springArchSteps(
  plan: SpringArchEnginePlan,
  environment: EngineEnvironment,
  log?: EngineLog,
): EngineSteps<boolean> {
  const directory = path.dirname(plan.output);
  rmSync(plan.output, { force: true });
  rmSync(path.join(directory, SPRING_ARCH_ENGINE_LOG), { force: true });
  clearEngineNotice(directory, SPRING_ARCH_STEP.step);
  const binary = findEngine(environment);
  if (binary === undefined) {
    return notChecked(plan, { reason: NO_ENGINE_REASON, failed: false }, log);
  }
  if (!engineReadsJdk(plan.javaHome)) {
    return notChecked(plan, { reason: noJdkReason(plan.javaHome), failed: false }, log);
  }
  const ran = yield* engineCall(plan, { binary, environment });
  if (ran.status !== 0 || !existsSync(plan.output)) {
    return notChecked(plan, { reason: engineFailure(ran), failed: true }, log);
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
