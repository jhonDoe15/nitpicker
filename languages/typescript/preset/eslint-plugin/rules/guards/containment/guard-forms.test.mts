import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../no-unsafe-path-join.mts';

const tester = typescriptRuleTester();
const HEAD = 'import fs from "node:fs"; import path from "node:path"; ';
const REAL = `${HEAD}export async function f(root, name) { const real = fs.realpathSync(path.join(root, name)); `;
const CHECK = 'if (!real.startsWith(base + path.sep)) { return; } }';
const OUTSIDE = '!file.startsWith("/srv" + path.sep)';

function guarded(helper: string, call: string): string {
  return `${HEAD}${helper} export function f(name) { const file = path.join("/srv", name); ${call}; return fs.readFileSync(file); }`;
}

function cases(codes: readonly string[]) {
  return codes.map((code) => ({ code }));
}

function unsafe(codes: readonly string[]) {
  return codes.map((code) => ({ code, errors: [{ messageId: 'unsafePath' }] }));
}

tester.run('no-unsafe-path-join: helpers that throw for a path outside', rule, {
  valid: cases([
    guarded(`function check(file) { if (${OUTSIDE}) throw new Error(); }`, 'check(file)'),
    guarded(
      `function check(file) { if (${OUTSIDE}) { throw new Error(); } }`,
      'check(file, ...rest)',
    ),
  ]),
  invalid: unsafe([
    guarded('', 'check(file)'),
    guarded(`function check(file) { if (${OUTSIDE}) throw new Error(); }`, 'check(...rest, file)'),
    guarded(
      `function check(file) {} function check(file) { if (${OUTSIDE}) throw new Error(); }`,
      'check(file)',
    ),
    guarded(`function check({ file }) { if (${OUTSIDE}) throw new Error(); }`, 'check(file)'),
    guarded('const check = (file) => file;', 'check(file)'),
  ]),
});

tester.run('no-unsafe-path-join: what may stand between a realpath and its check', rule, {
  valid: cases([
    `${REAL}const base = (await fs.realpathSync(root)) + path.sep; ${CHECK}`,
    `${REAL}const base = config.root; ${CHECK}`,
    `${HEAD}function check(file) { if (${OUTSIDE}) throw new Error(); } export function f(root, name) { const real = fs.realpathSync(path.join(root, name)); check(real); }`,
  ]),
  invalid: unsafe([
    `${REAL}const base = config[root]; ${CHECK}`,
    `${REAL}const base = root - 1; ${CHECK}`,
    `${REAL}const base = \`\${root}\`; ${CHECK}`,
    `${REAL} }`,
  ]),
});

tester.run('no-unsafe-path-join: names without dots', rule, {
  valid: cases([
    `${HEAD}export const f = (name) => fs.readFileSync(path.join("/srv", tag\`\\u.\${name.replaceAll(".", "")}\`));`,
  ]),
  invalid: unsafe([
    `${HEAD}export const f = (name) => fs.readFileSync(path.join("/srv", name.replaceAll(dot, "")));`,
    `${HEAD}export const f = (name) => fs.readFileSync(path.join("/srv", name.replaceAll(".", other)));`,
    `${HEAD}export const f = (name) => fs.readFileSync(path.join("/srv", name.trim()));`,
  ]),
});
