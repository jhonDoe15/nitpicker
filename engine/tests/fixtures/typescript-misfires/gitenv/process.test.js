import { execFileSync } from 'node:child_process';

for (const name of ['GIT_DIR', 'GIT_INDEX_FILE']) {
  delete process.env[name];
}

export function safe(cwd) {
  execFileSync('git', ['add', 'a'], { cwd });
}
