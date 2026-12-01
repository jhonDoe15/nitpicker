import { spawnSync } from 'node:child_process';
import { closeSync, mkdtempSync, openSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

type GitListing = {
  readonly cwd: string;
  readonly timeoutMs: number;
  readonly environment?: NodeJS.ProcessEnv;
};

/**
 * The non-empty lines git prints for `args`. The output goes to a file, not a pipe, because a
 * listing of a large checkout has no size a pipe buffer can promise; a failure or a timeout throws.
 */
export function gitLines(
  args: readonly string[],
  { cwd, timeoutMs, environment }: GitListing,
): string[] {
  const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-git-'));
  try {
    const file = path.join(directory, 'listing');
    const descriptor = openSync(file, 'w');
    try {
      const { status, error } = spawnSync('git', args, {
        cwd,
        env: environment,
        timeout: timeoutMs,
        stdio: ['ignore', descriptor, 'inherit'],
      });
      if (error !== undefined) {
        throw error;
      }
      if (status !== 0) {
        throw new Error(`git ${args.join(' ')} exited with ${String(status)}`);
      }
    } finally {
      closeSync(descriptor);
    }
    return readFileSync(file, 'utf8')
      .split(/\r\n|\r|\n/)
      .filter(Boolean);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}
