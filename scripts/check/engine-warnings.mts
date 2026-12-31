import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { TOOL_RUN_CEILING_MS } from '../../shared/processes/deadlines.mts';
import { whenInvoked } from '../../shared/entry/when-invoked.mjs';

const ENGINE_SOURCE = /^engine\/(?!tests\/fixtures\/).*\.(?:rs|toml|lock|c|h)$/u;

export const ENGINE_WARNINGS_CHECK: readonly string[] = ['scripts/check/engine-warnings.mts'];

export function buildsTheEngine(file: string): boolean {
  return ENGINE_SOURCE.test(file);
}

export type CargoRunner = {
  readonly cargo: (
    args: readonly string[],
    environment: NodeJS.ProcessEnv,
  ) => { readonly passed: boolean; readonly startProblem?: string | undefined };
  readonly stderr: { write(text: string): unknown };
};

export function engineWarningsExitCode(
  environment: NodeJS.ProcessEnv,
  { cargo, stderr }: CargoRunner,
): number {
  const { passed, startProblem } = cargo(['check', '--locked', '--tests', '--bins'], {
    ...environment,
    RUSTFLAGS: '-D warnings',
  });
  if (passed) {
    return 0;
  }
  stderr.write(`engine warnings check failed: ${startProblem ?? 'fix what cargo reports above'}\n`);
  return 1;
}

whenInvoked(import.meta.url, () => {
  process.exitCode = engineWarningsExitCode(process.env, {
    cargo: (args, env) => {
      const { status, error } = spawnSync('cargo', args, {
        cwd: path.resolve(import.meta.dirname, '../../engine'),
        stdio: 'inherit',
        timeout: TOOL_RUN_CEILING_MS,
        env,
      });
      return { passed: status === 0, startProblem: error?.message };
    },
    stderr: process.stderr,
  });
});
