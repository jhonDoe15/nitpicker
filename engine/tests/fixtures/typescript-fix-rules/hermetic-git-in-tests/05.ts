import { execFileSync } from 'child_process';
import { execFileSync as ef2, spawn as sp } from 'node:child_process';
import type { exec } from 'child_process';
import { type execSync as es } from 'child_process';
import * as cpns from 'node:child_process';
import { promisify } from 'node:util';
const run = promisify(execFileSync);
const git = 'git';
const gitArr = ['init'];
function wrap(c: string, ...a: string[]) { return ef2(c, a); }
function wrap2(a: string[], o: object) { return ef2('git', a, o); }
function wrap3(o: object) { return ef2('git', [], o); }
function wrap4(c: string) { return ef2(c, [], { cwd: 'x' }); }
wrap(git, 'x');
wrap2(gitArr, { cwd: 'q' });
wrap3({ cwd: 'q' });
wrap3({ env: { GIT_CONFIG_GLOBAL: 1, GIT_CONFIG_NOSYSTEM: 1 } });
wrap4('git');
wrap4(git);
wrap4(`git`);
wrap4('git' as const);
ef2(git, gitArr);
ef2(git as string, gitArr);
ef2(`git`, gitArr);
ef2(`${git}`, gitArr);
ef2('git ' + 'x', gitArr);
ef2(process.execPath, gitArr);
cpns.execFileSync('git');
cpns['execFileSync']('git');
cpns.execFileSync?.('git');
sp('git', gitArr, { stdio: 'inherit' });
sp('git', gitArr, { stdio: 'inherit', ...{} });
const o = { stdio: 'inherit' } as const;
sp('git', gitArr, o);
sp('git', gitArr, { ...o, env: { GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1' } });
sp('git', { ...o });
sp('git', o);
sp('git', gitArr, 5 as any);
function recursive(c: string): any { return ef2(c, [], recursive('git')); }
recursive('git');
const arrow = async (c: string, ...rest: string[]) => ef2(c, rest);
await arrow('git', 'a');
const holder = { run(c: string) { return ef2(c); } };
holder.run('git');
new Foo(ef2('git'));
function outer() { return function inner(c: string) { return ef2(c); }; }
outer()('git');
function withDefault(a = ef2('git')) {}
(function (c) { ef2(c); })('git');
