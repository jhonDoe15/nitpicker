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
