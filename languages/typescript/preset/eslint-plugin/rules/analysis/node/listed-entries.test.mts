import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../../guards/no-unsafe-path-join.mts';

const tester = typescriptRuleTester();
const HEAD = 'import fs from "node:fs"; import path from "node:path"; ';
const inFunction = (body: string, parameters = 'dir, extra') =>
  `${HEAD}export function f(${parameters}) { ${body} }`;
const read = (names: string) => `return ${names}.map((n) => fs.readFileSync(path.join(dir, n)));`;
const unsafe = (code: string) => ({ code, errors: [{ messageId: 'unsafePath' }] });

tester.run('no-unsafe-path-join listed entry sources', rule, {
  valid: [
    inFunction(read('(extra ? [] : fs.readdirSync(dir))')),
    inFunction(read("fs.readdirSync(dir, { 'encoding': 'utf8', 1: 2 })")),
    inFunction(read('fs.readdirSync(dir).filter(function (each) { return each.length > 0; })')),
    `import { "readdirSync" as list, readFileSync } from "node:fs"; import path from "node:path"; export function f(dir) { return list(dir).map((n) => readFileSync(path.join(dir, n))); }`,
    `${HEAD}const L = ['a']; for (const each of L) {} export function f(dir) { ${read('L')} }`,
  ],
  invalid: [
    inFunction('return fs.readdirSync(base()).map((n) => fs.readFileSync(path.join(base(), n)));'),
    inFunction(
      'return fs.promises.readdir(dir).then((names) => { names.push(extra); return names.map((n) => fs.readFileSync(path.join(dir, n))); });',
    ),
    inFunction(read('(extra ? extra : fs.readdirSync(dir))')),
    inFunction(`let names; names = extra; ${read('names')}`),
    inFunction(read(`extra${'.slice()'.repeat(25)}`)),
    inFunction(read("fs.readdirSync(dir, { 'encoding': 'hex' })")),
    inFunction(read('fs.readdirSync(dir).filter(extra)')),
    inFunction(read('fs.readdirSync(dir).filter((each, i, all) => all.push(extra))')),
    inFunction(read('fs.readdirSync(dir).filter((...rest) => rest.length > 0)')),
    inFunction(`const names = fs.readdirSync(dir); names[extra](extra); ${read('names')}`),
    inFunction(`const names = fs.readdirSync(dir); names[0]++; ${read('names')}`),
    inFunction(`var L = ['a']; ${read('L')}`, 'dir, L'),
    inFunction(`let names = fs.readdirSync(dir); names = extra; ${read('names')}`),
    `${HEAD}let files = require('node:fs'); files = makeFs(); export function f(dir) { ${read('files.readdirSync(dir)')} }`,
    inFunction(`let names; for (names of [extra]) {} ${read('names')}`),
    inFunction(read('extra.files.readdirSync(dir)')),
    inFunction(read('extra().readdirSync(dir)')),
    `${HEAD}declare const files: typeof fs; export function f(dir) { ${read('files.readdirSync(dir)')} }`,
    `${HEAD}declare const L: string[]; export function f(dir) { ${read('L')} }`,
    `${HEAD}let { readdirSync } = require('node:fs'); export function f(dir, extra) { readdirSync = extra; ${read('readdirSync(dir)')} }`,
    `import { readdirSync } from "node:fs"; ${HEAD}export function f(dir, extra) { const readdirSync = extra.make(); ${read('readdirSync(dir)')} }`,
    `import { readdirSync } from "node:fs"; ${HEAD}export function f(dir, require) { const readdirSync = require('node:fs'); ${read('readdirSync(dir)')} }`,
    `import { readdirSync } from "node:fs"; ${HEAD}export function f(dir, readdirSync) { var readdirSync = readdirSync; ${read('readdirSync(dir)')} }`,
  ].map(unsafe),
});

const load = (binding: string) =>
  `import fs from "node:fs"; import path from "node:path"; const disk = ${binding}; export function f(dir, extra) { return disk.readdirSync(dir).map((n) => fs.readFileSync(path.join(dir, n))); }`;

tester.run('no-unsafe-path-join listings of a required module', rule, {
  valid: [load("require('node:fs')")],
  invalid: [load("require('other-files')"), load('require(extra)'), load('makeFiles()')].map(
    unsafe,
  ),
});
