import { typescriptRuleTester, ruleModule } from '../../test-support/rule-tester.mts';
import { rule as noModuleLevelMutableState } from './no-module-level-mutable-state.mts';
import { rule as noProcessAccess } from './no-process-access-outside-composition-root.mts';
import { rule as noShellStringCommand } from './no-shell-string-command.mts';
import { rule as noUnknownMainFolder } from './no-unknown-main-folder.mts';
import { rule as noUnsafePathJoin } from './no-unsafe-path-join.mts';
import { withoutFixes } from '../../../eslint-config/rule-hints.mts';

const tester = typescriptRuleTester();
const adapter = '/repo/src/main/features/a/adapters/x.ts';
const HEAD = 'import fs from "node:fs"; import path from "node:path"; ';
const SPAWN = 'import { spawn, exec } from "node:child_process"; ';
const env = [{ messageId: 'envOutsideRoot' }];

tester.run(
  'no-module-level-mutable-state ignores calls that cannot mutate',
  noModuleLevelMutableState,
  {
    valid: [
      'const state = {}; export function f() { build().assign(state, {}); }',
      'const registry = {}; export function f() { registry[pick()](1); }',
    ].map((code) => ({ code })),
    invalid: [],
  },
);

tester.run(
  'no-process-access-outside-composition-root destructured and quoted names',
  noProcessAccess,
  {
    valid: [{ filename: adapter, code: 'const { ...rest } = process; export const all = rest;' }],
    invalid: [
      {
        filename: adapter,
        code: 'const { env = {} } = process; export const k = env.K;',
        errors: env,
      },
      {
        filename: adapter,
        code: 'import { "env" as vars } from "node:process"; export const k = vars.K;',
        errors: env,
      },
      { filename: adapter, code: 'export { "env" as vars } from "node:process";', errors: env },
    ],
  },
);

tester.run(
  'no-shell-string-command with quoted options',
  withoutFixes(ruleModule(noShellStringCommand)),
  {
    valid: [
      `${SPAWN}spawn("ls", [dir], { [\`cwd\`]: dir });`,
      `${SPAWN}spawn("/usr/bin/env", ["-c", dir]);`,
    ].map((code) => ({ code })),
    invalid: [
      {
        code: `${SPAWN}spawn("ls", [dir], { "shell": true });`,
        errors: [{ messageId: 'shellString' }],
      },
      {
        code: `${SPAWN}const options = { shell: true }; spawn("ls", [dir], options as object);`,
        errors: [{ messageId: 'shellString' }],
      },
      {
        code: `${SPAWN}declare const command: string; exec(command);`,
        errors: [{ messageId: 'shellString' }],
      },
      {
        code: `${SPAWN}spawn("C:\\\\tools\\\\bash", ["-c", dir]);`,
        errors: [{ messageId: 'shellProgram' }],
      },
    ],
  },
);

tester.run('no-unknown-main-folder for the features index', noUnknownMainFolder, {
  valid: [{ filename: '/repo/src/main/features/index.ts', code: 'export const a = 1;' }],
  invalid: [],
});

tester.run('no-unsafe-path-join with unusual paths and checks', noUnsafePathJoin, {
  valid: [
    `${HEAD}let a = b; let b = a; fs.readFileSync(path.join("/srv", a));`,
    `${HEAD}let p = q; let q = p; fs.readFileSync(p);`,
    `${HEAD}const VERSION = "v1"; export function f() { return fs.readFileSync(\`/srv/\${VERSION}/x\`); }`,
    `${HEAD}class A { #send; f(res, name) { res.#send(path.join("/srv", name)); } }`,
    `${HEAD}export function f(root, name) { const target = path.resolve(root, name); if (target.startsWith(\`\${root}/\`)) { return fs.readFileSync(target); } }`,
    `${HEAD}export function f(root, name, mode) { const target = path.resolve(root, name); switch (mode) { case 1: if (!target.startsWith(root + path.sep)) { return; } return fs.readFileSync(target); } }`,
    `${HEAD}let input; export function keep(value) { input = value; } const target = path.join("/srv", input); if (target.startsWith("/srv/")) { fs.readFileSync(target); }`,
  ].map((code) => ({ code })),
  invalid: [
    `${HEAD}export function f(root, name) { const target = path.resolve(root, name); if (target.startsWith(root)) { return fs.readFileSync(target); } }`,
    `${HEAD}export function f(root, name) { const target = path.resolve(root, name); if (target.endsWith(path.sep)) { return fs.readFileSync(target); } }`,
    `${HEAD}export function f(root, name) { const target = path.resolve(root, name); if (target.startsWith()) { return fs.readFileSync(target); } }`,
  ].map((code) => ({ code, errors: [{ messageId: 'unsafePath' }] })),
});

const RESOLVED = `${HEAD}export function f(root: string, name: string) { `;
const INSIDE_ROOT =
  'const rel = path.relative(root, real); if (rel === ".." || rel.startsWith(`..${path.sep}`)) { throw new Error(); }';

tester.run('no-unsafe-path-join accepts a realpath that is checked at once', noUnsafePathJoin, {
  valid: [
    `${RESOLVED}const real = fs.realpathSync(path.join(root, name)); const prefix = fs.realpathSync(root) + path.sep; if (!real.startsWith(prefix)) { throw new Error("outside " + real); } }`,
    `${RESOLVED}const real = fs.realpathSync(path.join(root, name)); if (!real.startsWith(root + path.sep) || !fs.statSync(real).isFile()) { return; } }`,
    `${RESOLVED}const real = fs.realpathSync(path.join(root, name)); ${INSIDE_ROOT} return fs.readFileSync(real); }`,
    `${RESOLVED}const real = fs.realpathSync(path.join(root, name)); const base = fs.realpathSync(root); if (!real.startsWith(base + path.sep)) { return ""; } return fs.readFileSync(real); }`,
    `${HEAD}import { realpath } from "node:fs/promises"; export async function f(root: string, name: string) { const real = await realpath(path.join(root, name)); ${INSIDE_ROOT} }`,
  ].map((code) => ({ code })),
  invalid: [
    `${RESOLVED}const real = fs.realpathSync(path.join(root, name)); return fs.readFileSync(real); }`,
    `${RESOLVED}const real = fs.realpathSync(path.join(root, name)); send(real); ${INSIDE_ROOT} }`,
    `${RESOLVED}const real = fs.realpathSync(path.join(root, name)); const sent = send(real); ${INSIDE_ROOT} }`,
    `${RESOLVED}let real = fs.realpathSync(path.join(root, name)); real = name; ${INSIDE_ROOT} }`,
    `${RESOLVED}const real = fs.statSync(path.join(root, name)); ${INSIDE_ROOT} }`,
    `${RESOLVED}const real = fs.realpathSync(path.join(root, name)); if (!real.startsWith(root + path.sep)) { fs.rmSync(real); return; } }`,
    `${RESOLVED}const real = fs.realpathSync(path.join(root, name)); if (path.relative(root, real).startsWith("..")) { return fs.readFileSync(real); } }`,
    `${RESOLVED}const real = fs.realpathSync(path.join(root, name)); if (send(real) || !real.startsWith(root + path.sep)) { return; } }`,
    `${RESOLVED}const real = fs.realpathSync(path.join(root, name)); const other = fs.realpath(real, send); ${INSIDE_ROOT} }`,
    `${RESOLVED}const real = fs.realpathSync(path.join(root, name)); const { a = send(real) } = root; ${INSIDE_ROOT} }`,
    `${RESOLVED}fs.realpath(path.join(root, name), send); }`,
    `${HEAD}import { realpath } from "node:fs/promises"; export function f(root: string, name: string) { const real = realpath(path.join(root, name)); ${INSIDE_ROOT} }`,
  ].map((code) => ({ code, errors: [{ messageId: 'unsafePath' }] })),
});
