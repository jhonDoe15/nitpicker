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
  NO_ENGINE_REASON,
  noJdkReason,
} from '../../../../shared/engine/notices/engine-notices.mts';

export type ForbiddenApisEnginePlan = {
  readonly report: string;
  readonly classDirectories: readonly string[];
  readonly libraries: readonly string[];
  readonly signatures: string;
  readonly javaHome: string;
  readonly timeoutMs?: number | undefined;
};

export const FORBIDDEN_ENGINE_LOG = 'forbidden-apis-engine-log.txt';
const ENGINE_USED = 'the engine wrote this report\n';

export function forbiddenApisPlanOf(plan: unknown): ForbiddenApisEnginePlan {
  return {
    report: String(fieldOf(plan, 'report')),
    classDirectories: textsOf(fieldOf(plan, 'classDirectories')),
    libraries: textsOf(fieldOf(plan, 'libraries')),
    signatures: String(fieldOf(plan, 'signatures')),
    javaHome: String(fieldOf(plan, 'javaHome')),
  };
}

function leftToTool(
  plan: ForbiddenApisEnginePlan,
  reason: string,
  log: EngineLog | undefined,
): false {
  rmSync(plan.report, { force: true });
  writeFileSync(
    path.join(path.dirname(plan.report), FORBIDDEN_ENGINE_LOG),
    `forbiddenapis runs: ${reason}\n`,
  );
  log?.write(`nitpicker: the engine did not check forbidden APIs, forbiddenapis does: ${reason}\n`);
  return false;
}

function* engineCall(
  plan: ForbiddenApisEnginePlan,
  { binary, environment }: { binary: string; environment: EngineEnvironment },
): EngineSteps<EngineRun> {
  const scratch = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-forbidden-apis-'));
  const libraries = path.join(scratch, 'classpath.txt');
  writeFileSync(libraries, plan.libraries.map((entry) => `${entry}\n`).join(''));
  try {
    return yield {
      argumentList: [
        'forbidden-apis',
        ...['--signatures', plan.signatures],
        ...['--out', plan.report],
        ...['--classpath', libraries],
        ...['--jdk', plan.javaHome],
        ...plan.classDirectories,
      ],
      binary,
      environment,
      timeoutMs: plan.timeoutMs,
    };
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

function* forbiddenApisSteps(
  plan: ForbiddenApisEnginePlan,
  environment: EngineEnvironment,
  log?: EngineLog,
): EngineSteps<boolean> {
  const directory = path.dirname(plan.report);
  rmSync(plan.report, { force: true });
  rmSync(path.join(directory, FORBIDDEN_ENGINE_LOG), { force: true });
  const binary = findEngine(environment);
  if (binary === undefined) {
    return leftToTool(plan, NO_ENGINE_REASON, log);
  }
  if (!engineReadsJdk(plan.javaHome)) {
    return leftToTool(plan, noJdkReason(plan.javaHome), log);
  }
  const { status, stderr } = yield* engineCall(plan, { binary, environment });
  if (status !== 0 || !existsSync(plan.report)) {
    const why = stderr.trim() === '' ? `exit status ${String(status)}` : stderr.trim();
    return leftToTool(plan, why, log);
  }
  writeFileSync(path.join(directory, FORBIDDEN_ENGINE_LOG), ENGINE_USED);
  return true;
}

export function forbiddenApisOnEngine(
  plan: ForbiddenApisEnginePlan,
  environment: EngineEnvironment,
  { run, log }: EngineHooks = {},
): boolean {
  return runSteps(forbiddenApisSteps(plan, environment, log), run);
}
