import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { actionPinProblems } from './action-pins/action-pins.mts';
import { type CheckStep, checkSteps } from './check/check-steps.mts';
import { TOOL_RUN_CEILING_MS } from '../shared/processes/deadlines.mts';
import { whenInvoked } from '../shared/entry/when-invoked.mjs';

const repositoryRoot = fileURLToPath(new URL('..', import.meta.url));

function stepPasses({ args, environment }: CheckStep): boolean {
  const { status } = spawnSync(process.execPath, args, {
    cwd: repositoryRoot,
    stdio: 'inherit',
    timeout: TOOL_RUN_CEILING_MS,
    env: environment,
  });
  return status === 0;
}

export type CheckRunner = {
  readonly passes: (step: CheckStep) => boolean;
  readonly pinProblems: () => readonly string[];
  readonly stderr: { write(text: string): unknown };
};

export function checkExitCode(
  testArguments: readonly string[],
  environment: NodeJS.ProcessEnv,
  { passes, pinProblems, stderr }: CheckRunner,
): number {
  const failedSteps = checkSteps(testArguments, environment)
    .filter((step) => !passes(step))
    .map(({ name }) => name);
  const failed = [...pinProblems(), ...failedSteps];
  if (failed.length === 0) {
    return 0;
  }
  stderr.write(`check failed: ${failed.join(', ')}\n`);
  return 1;
}

whenInvoked(import.meta.url, (testArguments) => {
  process.exitCode = checkExitCode(testArguments, process.env, {
    passes: stepPasses,
    pinProblems: () => actionPinProblems(repositoryRoot),
    stderr: process.stderr,
  });
});
