import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule as noUnsafePathJoin } from './no-unsafe-path-join.mts';

const tester = typescriptRuleTester();
const HEAD = 'import fs from "node:fs"; import path from "node:path"; ';

function inFunction(body: string, parameters = 'dir') {
  return `${HEAD}export function f(${parameters}) { ${body} }`;
}

tester.run('no-unsafe-path-join with directory listings', noUnsafePathJoin, {
  valid: [
    {
      code: `${HEAD}const NAMES = ['a.json', 'b.json']; export function f(dir) { return NAMES.map((name) => fs.readFileSync(path.join(dir, name))); }`,
    },
    {
      code: inFunction(
        "for (const n of ['a', 'b']) { fs.readFileSync(path.join(dir, 'x', n)); } return (['c'] as const).some((c) => fs.existsSync(path.join(dir, 'x', c)));",
      ),
    },
    {
      code: 'import { readdirSync, readFileSync } from "node:fs"; import { join } from "node:path"; function f(dir) { return readdirSync(dir).map(name => readFileSync(join(dir, name))); }',
    },
    {
      code: inFunction(
        'return fs.readdirSync("/srv").map(name => fs.readFileSync(path.join("/srv", name)));',
      ),
    },

    {
      code: inFunction(
        'try { return fs.readFileSync(dir); } catch (name) { return fs.readFileSync(path.join(dir, name)); }',
      ),
    },
    {
      code: `${HEAD}import name from "./name.mjs"; export function f(dir) { return fs.readFileSync(path.join(dir, name)); }`,
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir, { withFileTypes: true }).map((e) => fs.readFileSync(path.join(e.parentPath, e.name)));',
      ),
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir, { recursive: true }).map((name) => fs.readFileSync(path.join(dir, name)));',
      ),
    },
    {
      code: `import { readdir, readFile } from "node:fs/promises"; import path from "node:path"; export function f(dir) { return readdir(dir).then((names) => names.map((name) => readFile(path.join(dir, name)))); }`,
    },
    {
      code: inFunction(
        'const names = fs.existsSync(dir) ? fs.readdirSync(dir).sort() : []; return names.flatMap((name) => fs.readFileSync(path.join(dir, name)));',
      ),
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir).map((name) => fs.readFileSync(path.join(dir, name), "utf8"));',
      ),
    },
    {
      code: `import { readdirSync, readFileSync } from "node:fs"; import { join } from "node:path"; export function f(root) { for (const entry of readdirSync(root)) { readFileSync(join(root, entry)); } }`,
    },
    {
      code: inFunction(
        'const names = fs.readdirSync(dir).filter((n) => n.endsWith(".json")); return names.map((name) => fs.readFileSync(path.join(dir, name)));',
      ),
    },
    {
      code: `import fs from "node:fs/promises"; import path from "node:path"; export async function f(dir) { const names = await fs.readdir(dir); await Promise.all(names.map(async (name) => fs.readFile(path.join(dir, name)))); }`,
    },
    {
      code: `import { readdir, readFile } from "node:fs/promises"; import path from "node:path"; export async function f(dir) { for (const name of await readdir(dir)) { await readFile(path.join(dir, name)); } }`,
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir, { withFileTypes: true }).map((entry) => fs.readFileSync(path.join(dir, entry.name)));',
      ),
    },
    {
      code: `import { opendirSync, statSync } from "node:fs"; import path from "node:path"; export function f(dir) { const handle = opendirSync(dir); for (const entry of handle) { statSync(path.join(dir, entry.name)); } }`,
    },
    {
      code: inFunction(
        `return fs.readdirSync(dir).map((name) => fs.readFileSync(\`\${dir}/\${name}\`));`,
      ),
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir.root).map((name) => fs.readFileSync(path.join(dir.root, name)));',
      ),
    },
  ],
  invalid: [
    ...[
      '[L[0]] = [extra];',
      '({ x: L[0] } = { x: extra });',
      'for (L[0] of [extra]) {}',
      'L.push!(extra);',
    ].map((write) => ({
      code: `${HEAD}const L = ['a']; export function f(dir, extra) { ${write} return L.map((n) => fs.readFileSync(path.join(dir, n))); }`,
      errors: [{ messageId: 'unsafePath' as const }],
    })),
    {
      code: `${HEAD}export const L = ['a']; export function f(dir) { return L.map((n) => fs.readFileSync(path.join(dir, n))); }`,
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: `${HEAD}const NAMES = ['a']; export function f(dir, extra) { NAMES.push(extra); return NAMES.map((name) => fs.readFileSync(path.join(dir, name))); }`,
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: `${HEAD}let names = ['a']; export function f(dir) { return names.map((name) => fs.readFileSync(path.join(dir, name))); }`,
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return [dir, "a"].map((name) => fs.readFileSync(path.join("/srv", name)));',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },

    {
      code: inFunction(
        'return fs.readdirSync(dir).map(name => fs.readFileSync(path.join(dir, name)));',
        'dir, path',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'path.join = extra; return fs.readdirSync(dir).map(name => fs.readFileSync(path.join(dir, name)));',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: 'import { readdirSync, readFileSync } from "node:fs"; import { join } from "node:path"; function f(dir, join) { return readdirSync(dir).map(name => readFileSync(join(dir, name))); }',
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: 'import { readdirSync, readFileSync } from "node:fs"; let { join } = require("node:path"); function f(dir, extra) { join = extra; return readdirSync(dir).map(name => readFileSync(join(dir, name))); }',
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: 'import { readdirSync, readFileSync } from "node:fs"; import path from "node:path"; function f(dir) { return readdirSync(dir, "base64").map(name => readFileSync(path.join(dir, name))); }',
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: 'import { readdirSync, readFileSync } from "node:fs"; import path from "node:path"; function f(dir, options) { return readdirSync(dir, options).map(name => readFileSync(path.join(dir, name))); }',
      errors: [{ messageId: 'unsafePath' }],
    },

    {
      code: inFunction(
        'return fs.readdirSync("/srv").map(name => fs.readFileSync(path.join("/other", name)));',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },

    {
      code: inFunction(
        'return fs.readdirSync(dir, { withFileTypes: true }).sort((a, b) => { a.name = extra; return 0; }).map(entry => fs.readFileSync(path.join(dir, entry.name)));',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },

    {
      code: inFunction(
        'return fs.readdirSync(dir.root).map(name => { dir.root = extra; return fs.readFileSync(path.join(dir.root, name)); });',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'fs.readdirSync = extra; return fs.readdirSync(dir).map(name => fs.readFileSync(path.join(dir, name)));',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'const alias = fs; alias.readdirSync = extra; return fs.readdirSync(dir).map(name => fs.readFileSync(path.join(dir, name)));',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir, { withFileTypes: true }).map(entry => { const state = { entry }; state.entry.name = extra; return fs.readFileSync(path.join(dir, entry.name)); });',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },

    {
      code: inFunction(
        'const names = fs.readdirSync(dir); const alias = names; alias.push(extra); return names.map(name => fs.readFileSync(path.join(dir, name)));',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir, { withFileTypes: true }).map(entry => { entry.name = extra; return fs.readFileSync(path.join(dir, entry.name)); });',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir).map(name => fs.readFileSync(path.join(dir, "..", name)));',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        `return fs.readdirSync(dir).map(name => fs.readFileSync(\`\${dir}/../\${name}\`));`,
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir).map(name => fs.readFileSync(dir + "/../" + name));',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir, "base64").map(name => fs.readFileSync(path.join(dir, name)));',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir, { encoding: "ascii" }).map(name => fs.readFileSync(path.join(dir, name)));',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir).map((name, i, names) => { names.push(extra); return fs.readFileSync(path.join(dir, name)); });',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'for (const name of fs.readdirSync(dir)) { fs.readFileSync(path.join(extra, name)); }',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir, { withFileTypes: true }).filter(entry => { entry.name = extra; return true; }).map(entry => fs.readFileSync(path.join(dir, entry.name)));',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'const names = fs.readdirSync(dir); names["push"](extra); return names.map(name => fs.readFileSync(path.join(dir, name)));',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir, { withFileTypes: true }).map(entry => { const alias = entry; alias.name = extra; return fs.readFileSync(path.join(dir, entry.name)); });',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: 'import fs from "node:fs"; import path from "node:path"; function outer(fs, dir) { return fs.readdirSync(dir).map(name => fs.readFileSync(path.join(dir, name))); }',
      errors: [{ messageId: 'unsafePath' }],
    },

    {
      code: inFunction(
        'const names = fs.readdirSync(dir); names.push(extra); return names.map((name) => fs.readFileSync(path.join(dir, name)));',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'for (let name of fs.readdirSync(dir)) { name = extra; fs.readFileSync(path.join(dir, name)); }',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir).map((name) => { name = extra; return fs.readFileSync(path.join(dir, name)); });',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir).map((name) => { dir = extra; return fs.readFileSync(path.join(dir, name)); });',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir, { withFileTypes: true }).map((e) => fs.readFileSync(path.join(extra, e.name)));',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'const names = flag ? fs.readdirSync(dir) : fs.readdirSync(other); return names.map((name) => fs.readFileSync(path.join(dir, name)));',
        'dir, other, flag',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir).map((name) => fs.readFileSync(path.join(other, name)));',
        'dir, other',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir).map((name) => fs.readFileSync(path.join(dir, name, extra)));',
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        `return fs.readdirSync(dir).map((name) => fs.readFileSync(path.join(dir, \`\${name}/\${extra}\`)));`,
        'dir, extra',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir).map((name) => fs.readFileSync(path.join(path.join(dir, name), requested)));',
        'dir, requested',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return fs.readdirSync(other).map((name) => fs.readFileSync(path.join(dir, name)));',
        'dir, other',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction('return fs.readFileSync(path.join(dir, name));', 'dir, name'),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir).map((name) => fs.readFileSync(path.join("/srv", name)));',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return fs.readdirSync(dir).map((name, index) => fs.readFileSync(path.join(dir, String(index) + requested)));',
        'dir, requested',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
    {
      code: inFunction(
        'return names.map((name) => fs.readFileSync(path.join(dir, name)));',
        'dir, names',
      ),
      errors: [{ messageId: 'unsafePath' }],
    },
  ],
});
