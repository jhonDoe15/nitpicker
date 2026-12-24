import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-read-all-before-pass.mts';

const tester = typescriptRuleTester();

const READ_ALL = (name: string) => ({ messageId: 'readAll', data: { name } });
const FS = 'import { readFile } from "node:fs/promises";\nimport fs from "node:fs";\n';
const DECLARE = '\ndeclare function summarize(text: string): void;';

tester.run('no-read-all-before-pass', rule, {
  valid: [
    'export const limit = 5;',
    `${FS}export async function f(ids: string[]) { const rows = await store.load(ids); return rows; }`,
    `${FS}export async function f(paths: string[]) { const documents = await Promise.all(paths.map((path) => readFile(path, "utf8"))); for (const document of documents) { await fs.promises.writeFile("out", document); } }`,
    `${FS}export async function f(paths: string[]) { const documents = await Promise.all(paths.map((path) => readFile(path, "utf8"))); documents.forEach((document, index) => { writeBack(paths[index]!, document); }); }\ndeclare function writeBack(path: string, text: string): void;`,
    `${FS}export async function f(paths: string[]) { for (const path of paths) { summarize(await readFile(path, "utf8")); } }${DECLARE}`,
    `${FS}export async function f() { const documents = await Promise.all(["a.json", "b.json"].map((path) => readFile(path, "utf8"))); for (const document of documents) summarize(document); }${DECLARE}`,
    `${FS}export async function f(paths: string[]) { const documents = await Promise.all(paths.map((path) => readFile(path, "utf8"))); return documents; }`,
    `${FS}export async function f(paths: string[]) { const documents = await Promise.all(paths.map((path) => readFile(path, "utf8"))); for (const document of documents) summarize(document); console.log(documents.length); }${DECLARE}`,
    `${FS}export async function f(paths: string[]) { const documents = await Promise.all(paths.map((path) => readFile(path, "utf8"))); for (const [index, document] of documents.entries()) summarize(document + String(index)); }${DECLARE}`,
    `${FS}export async function f(paths: string[]) { const documents = await Promise.all(paths.map((path) => readFile(path, "utf8"))); for (const document of documents) { summarize(document + String(documents.length)); } }${DECLARE}`,
    `${FS}export async function f(paths: string[], rounds: number[]) { const documents = await Promise.all(paths.map((path) => readFile(path, "utf8"))); for (const round of rounds) { for (const document of documents) summarize(document + String(round)); } }${DECLARE}`,
    `${FS}export async function f(paths: string[]) { const documents = await Promise.all(paths.map((path) => load(path))); for (const document of documents) summarize(document); }${DECLARE}\ndeclare function load(path: string): Promise<string>;`,
    `${FS}export function f(paths: string[]) { const texts: string[] = []; for (const path of paths) { texts.push(fs.readFileSync(path, "utf8")); } texts.sort(); for (const text of texts) summarize(text); }${DECLARE}`,
  ],
  invalid: [
    {
      code: `${FS}export async function f(paths: string[]) { const documents = await Promise.all(paths.map((path) => readFile(path, "utf8"))); for (const document of documents) summarize(document); }${DECLARE}`,
      errors: [READ_ALL('documents')],
    },
    {
      code: `${FS}export function f(paths: string[]) { const contents: string[] = []; for (const path of paths) { contents.push(fs.readFileSync(path, "utf8")); } for (const content of contents) { summarize(content); } }${DECLARE}`,
      errors: [READ_ALL('contents')],
    },
    {
      code: `${FS}export function f(paths: string[]) { const configs = paths.map((path) => JSON.parse(fs.readFileSync(path, "utf8")) as { name: string }); configs.forEach((config) => console.log(config.name)); }`,
      errors: [READ_ALL('configs')],
    },
    {
      code: `${FS}export async function f(paths: string[]) { const texts = []; for (const path of paths) texts.push(await readFile(path, "utf8")); for (const text of texts) summarize(text); }${DECLARE}`,
      errors: [READ_ALL('texts')],
    },
  ],
});

const texts = (init: string, use = 'for (const text of texts) summarize(text);') => ({
  code: `${FS}export async function f(paths: string[]) { const texts = ${init}; ${use} }${DECLARE}`,
});
const READ = 'paths.map((path) => readFile(path, "utf8"))';
const filled = (loop: string) => ({
  code: `${FS}export function f(paths: string[]) { const texts: any[] = []; ${loop} for (const text of texts) summarize(text); }${DECLARE}`,
});

tester.run('no-read-all-before-pass filling shapes', rule, {
  valid: [
    texts('await load(paths)'),
    texts('await Promise.all(load(paths))'),
    texts('await Promise.race(paths.map((path) => readFile(path, "utf8")))'),
    texts('await all(paths)'),
    texts('await tasks[0](paths)'),
    texts('paths[how]((path) => readFile(path, "utf8"))'),
    texts('paths.filter((path) => readFile(path, "utf8"))'),
    texts('paths.map((path) => path)'),
    texts('paths.map((path) => JSON.parse())'),
    texts('paths.map((path) => stores[0](path))'),
    texts('paths.map(load)'),
    texts(READ, 'show(texts);'),
    texts(READ, 'texts.forEach(summarize, this);'),
    texts(READ, 'const done = texts.forEach(summarize);'),
    texts(READ, 'texts.map(summarize);'),
    filled('flush();'),
    filled('for (const path of ["a"]) { texts.push(fs.readFileSync(path)); }'),
    filled('for (const path of paths) { texts.push(fs.readFileSync(path)); flush(); }'),
    filled('for (const path of paths) flush = path;'),
    filled('for (const path of paths) texts.push(path, path);'),
    filled('for (const path of paths) push(fs.readFileSync(path));'),
    filled('for (const path of paths) other.push(fs.readFileSync(path));'),
    filled('for (const path of paths) texts.unshift(fs.readFileSync(path));'),
  ],
  invalid: [
    {
      ...texts(`await Promise.all(${READ})`, 'texts.forEach(summarize);'),
      errors: [READ_ALL('texts')],
    },
  ],
});

tester.run('no-read-all-before-pass: callbacks and loops of other shapes', rule, {
  valid: [
    texts('paths.map((path) => { log(path); })'),
    texts(
      'await Promise.all(paths.map((path) => readFile(path, "utf8")))',
      'for (const text of texts) { fs.closeSync(1); fs.appendFileSync("a", text); }',
    ),
    {
      code: `${FS}export function f(paths: string[]) { for (const texts = []; texts.length < 3; ) { texts.push(1); } }`,
    },
  ],
  invalid: [],
});
