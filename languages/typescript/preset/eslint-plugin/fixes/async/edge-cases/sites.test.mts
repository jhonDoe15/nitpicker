import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../../../rules/async/no-sync-node-api-in-async.mts';
import { declines, fixes, FS } from '../test-support/sync-fs-cases.mts';

const READ = "fs.readFileSync('a')";
const AWAITED = "await fs.promises.readFile('a')";
const body = (text: string) => `${FS}export async function g(n: number) { ${text} }`;
const rewrites = (before: string, after: string) => fixes(body(before), body(after));

typescriptRuleTester().run('no-sync-node-api-in-async: where a sync call sits', rule, {
  valid: [],
  invalid: [
    rewrites(`return { a: ${READ} };`, `return { a: ${AWAITED} };`),
    rewrites(`return { [${READ}]: 1 };`, `return { [(${AWAITED})]: 1 };`),
    rewrites(`return 2 ** ${READ}.length;`, `return 2 ** (${AWAITED}).length;`),
    rewrites(`return ${READ} ** 2;`, `return (${AWAITED}) ** 2;`),
    rewrites(`return ${READ} + n;`, `return ${AWAITED} + n;`),
    fixes(
      `${FS}export default async function () { ${READ}; }`,
      `${FS}export default async function () { ${AWAITED}; }`,
    ),
  ],
});

typescriptRuleTester().run('no-sync-node-api-in-async: shared objects around a sync call', rule, {
  valid: [],
  invalid: [
    declines(`${FS}const cache = {};\nexport async function g() { cache.a = ${READ}; }`),
    declines(`${FS}const cache = [];\nexport async function g() { cache[0] = ${READ}; }`),
    declines(`${FS}const cache = new Map();\nexport async function g() { cache.a = ${READ}; }`),
    fixes(
      `${FS}const name = 'x';\nexport async function g() { name.a = ${READ}; }`,
      `${FS}const name = 'x';\nexport async function g() { name.a = ${AWAITED}; }`,
    ),
    fixes(
      `${FS}declare const cache: any;\nexport async function g() { cache.a = ${READ}; }`,
      `${FS}declare const cache: any;\nexport async function g() { cache.a = ${AWAITED}; }`,
    ),
    fixes(body(`make().a = ${READ};`), body(`make().a = ${AWAITED};`)),
    fixes(
      `${FS}const seen = makeSet();\nexport async function g() { seen.clear(); ${READ}; }`,
      `${FS}const seen = makeSet();\nexport async function g() { seen.clear(); ${AWAITED}; }`,
    ),
  ],
});

typescriptRuleTester().run('no-sync-node-api-in-async: arguments that may be descriptors', rule, {
  valid: [],
  invalid: [
    declines(`${FS}export async function g() { return fs.readFileSync(make()()); }`),
    declines(
      `${FS}import path from 'node:path';\nexport async function g() { return fs.readFileSync(path['join']('a')); }`,
    ),
    declines(
      `${FS}import join = require('node:path');\nexport async function g() { return fs.readFileSync(join('a')); }`,
    ),
    declines(
      `${FS}import { sep } from 'node:path';\nexport async function g() { return fs.readFileSync(sep('a')); }`,
    ),
  ],
});

typescriptRuleTester().run('no-sync-node-api-in-async: modules with no promise twin', rule, {
  valid: [],
  invalid: [
    declines("import fs from 'graceful-fs';\nexport async function g() { fs.readFileSync('a'); }"),
  ],
});

const handler = `${FS}const h = async () => { ${READ}; };`;
const registered = (call: string) =>
  fixes(`${handler}\n${call}`, `${handler.replace(READ, AWAITED)}\n${call}`);

typescriptRuleTester().run(
  'no-sync-node-api-in-async: handlers of calls that are no listeners',
  rule,
  {
    valid: [],
    invalid: [registered("subscribe('exit', h);"), registered("process['on']('exit', h);")],
  },
);
