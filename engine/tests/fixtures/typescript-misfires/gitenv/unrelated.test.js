import { execFileSync } from 'node:child_process';

delete process.env.PATH;

export function leaking(cwd) {
  execFileSync('git', ['add', 'GIT_DIR'.toLowerCase()], { cwd });
}

export const note = 'a hook sets GIT_DIR';
