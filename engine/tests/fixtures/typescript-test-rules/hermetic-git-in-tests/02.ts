import { execFileSync, spawnSync } from 'node:child_process';
import { promisify } from 'node:util';
function git(...args: string[]) { return execFileSync('git', args, { cwd: 'x' }); }
function run(cmd: string, ...args: string[]) { return spawnSync(cmd, args); }
function runEnv(cmd: string, args: string[], env = {}) { return spawnSync(cmd, args, { env }); }
const sh = (c: string) => execFileSync(c);
const gitBare = (...a) => execFileSync('git', a);
const rev = (r: string) => execFileSync('git', ['rev-parse', r], { cwd: '/x', env: { GIT_CONFIG_GLOBAL: '/dev/null' } });
function once() { execFileSync('git', ['init'], { env: {} }); }
git('init');
git('status');
run('git', 'init');
run('node', 'x');
run('git');
sh('git');
sh('git status');
gitBare('init');
gitBare('init');
rev('HEAD');
runEnv('git', ['x']);
const fn = function (c) { return spawnSync(c, ['a']); };
fn('git');
function viaLocal(c: string) { const inner = () => spawnSync(c, []); return inner(); }
viaLocal('git');
async function awaited(c: string, o?: object) { await promisified(c); }
const promisified = promisify(execFileSync);
function takes(...rest: string[]) { return spawnSync('git', rest); }
takes('a', 'b');
takes();
function two(c = 'git') { return spawnSync(c); }
two('git');
function three({ c }) { return spawnSync(c); }
three({ c: 'git' });
function four(c: string) { return spawnSync(c, [c]); }
four('git');
function five(a: string) { return spawnSync('git', [a], { cwd: 'x' }); }
five('init');
function six(a: string) { return spawnSync('git', [a], { env: { GIT_CONFIG_GLOBAL: 'x', GIT_CONFIG_NOSYSTEM: '1' } }); }
six('init');
const seven = (a: string) => spawnSync('git', ['x', a], {});
seven('q');
seven('q');
describe('x', () => { it('y', () => { git('status'); }); });
