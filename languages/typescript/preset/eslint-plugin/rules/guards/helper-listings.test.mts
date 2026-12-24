import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule as noUnsafePathJoin } from './no-unsafe-path-join.mts';

const tester = typescriptRuleTester();
const HEAD = 'import fs from "node:fs"; import path from "node:path"; ';
const LIST = 'function list(root) { return fs.readdirSync(root); } ';
const READ = 'return list(dir).map((name) => fs.readFileSync(path.join(dir, name)));';

function using(helper: string, body = READ, parameters = 'dir, extra') {
  return `${HEAD}${helper}export function f(${parameters}) { ${body} }`;
}

tester.run(
  'no-unsafe-path-join with a listing returned by a function of the file',
  noUnsafePathJoin,
  {
    valid: [
      using(LIST),
      using(LIST, 'for (const name of list(dir)) { fs.readFileSync(path.join(dir, name)); }'),
      using(
        'const list = (root) => fs.readdirSync(root).filter((name) => name.endsWith(".java")); ',
      ),
      using(
        'function list(root) { if (!fs.existsSync(root)) { return []; } const found = fs.readdirSync(root); return found.toSorted(); } ',
      ),
      using(
        'function list(kind, root) { return fs.readdirSync(root, { withFileTypes: true }); } ',
        'return list(extra, dir).map((entry) => fs.readFileSync(path.join(dir, entry.name)));',
      ),
      using(
        'async function list(root) { return readdir(root); } ',
        'for (const name of await list(dir)) { fs.readFileSync(path.join(dir, name)); }',
      )
        .replace(HEAD, `${HEAD}import { readdir } from "node:fs/promises"; `)
        .replace('export function', 'export async function'),
      using(
        `function all(root) { return fs.readdirSync(root); } function list(root) { return all(root); } `,
      ),
      using(LIST, 'return list(dir).map((name) => fs.readFileSync(tools().join(dir, name)));'),
    ],
    invalid: [
      using(LIST, 'return list(dir).map((name) => fs.readFileSync(path.join(extra, name)));'),
      using(LIST, 'return list(...dir).map((name) => fs.readFileSync(path.join(dir, name)));'),
      using('function list() { return fs.readdirSync(DIRECTORY); } '),
      using(LIST, 'return [list][0](dir).map((name) => fs.readFileSync(path.join(dir, name)));'),
      using(
        LIST,
        'return list(dir).map((name) => fs.readFileSync(path.join(dir, tools().join(name))));',
      ),
      using(`${LIST}list = (names) => names; `),
      using('import { list } from "./list.mjs"; '),
      using('function list(root) { return [root]; } '),
      using('function list(root) { root = "/"; return fs.readdirSync(root); } '),
      using('function list(root, names) { return names ? names : fs.readdirSync(root); } '),
      using(
        'function list(root, names) { if (names) { return names; } return fs.readdirSync(root); } ',
      ),
      using('function* list(root) { return fs.readdirSync(root); } '),
      using('function list(root) { return fs.readdirSync(path.dirname(root)); } '),
      using('function list(root) { return list(root); } '),
      using('function list({ root }) { return fs.readdirSync(root); } '),
      using('function list(root) { return fs.readdirSync(root).map((name) => name + root); } '),
    ].map((code) => ({ code, errors: [{ messageId: 'unsafePath' as const }] })),
  },
);
