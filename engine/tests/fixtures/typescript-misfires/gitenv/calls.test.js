import { execFileSync, execSync } from 'node:child_process';
import { withoutGitEnv } from './helpers.js';

const WITHOUT_REPOSITORY = { GIT_DIR: undefined, GIT_INDEX_FILE: undefined };
const filtered = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith('GIT_')));
const deleted = { ...process.env };
delete deleted.GIT_DIR;
const looped = { ...process.env };
for (const name of ['GIT_DIR', 'GIT_INDEX_FILE']) {
  delete looped[name];
}
const passed = { ...process.env };
drop(passed);
const other = { ...process.env };
delete other.PATH;
other[process.argv[2]] = '1';
beforeAll(() => {
  process.env = { ...process.env, HOME: '/tmp' };
  process.env[process.argv[2]] = '1';
});

function drop(environment) {
  delete environment.GIT_DIR;
}

export function safe(cwd) {
  execFileSync('git', ['init'], { cwd, env: filtered });
  execFileSync('git', ['init'], { cwd, env: { ...process.env, ...WITHOUT_REPOSITORY } });
  execFileSync('git', ['init'], { cwd, env: deleted });
  execFileSync('git', ['init'], { cwd, env: looped });
  execFileSync('git', ['init'], { cwd, env: passed });
  execFileSync('git', ['init'], { cwd, env: { ...process.env, ...withoutGitEnv() } });
  execSync('env -u GIT_DIR git init', { cwd });
}

export function leaking(cwd) {
  execFileSync('git', ['add', 'a'], { cwd });
  execFileSync('git', ['add', 'a'], { cwd, env: { ...process.env } });
  execFileSync('git', ['add', 'a'], { cwd, env: other });
}
