import { afterAll } from 'vitest';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { typedCases } from '../../test-support/typed-cases.mts';
import { rule } from './no-ambiguous-lookup-key.mts';

const { tester, cleanup, typed } = typedCases('nitpicker-lookup-keys-');
afterAll(cleanup);

const HEADER = 'const cells = new Map<string, number>();\nconst seen = new Set<string>();\n';
const ERROR = [{ messageId: 'ambiguousKey' }];

function body(code: string) {
  const params = "row: string, col: string, n: number, id: string, kind: 'a' | 'b', obj: { x: 1 }";
  return `${HEADER}export function run(${params}) {\n${code}\n}`;
}

tester.run('no-ambiguous-lookup-key', rule, {
  valid: [
    `let x = 1; export const y = \`\${x}-\${x}\`;`,
    body('cells.set(JSON.stringify([row, col]), 1);'),
    body(`cells.set(\`\${n}-\${n}\`, 1);`),
    body(`cells.set(\`\${kind}:\${n}\`, 1);`),
    body(`cells.set(\`\${row}\`, 1);`),
    body(`cells.set(\`\${n.toString()}:\${String(n)}\`, 1);`),
    body(`cells.set(\`\${row}_\${Date.now()}_\${col}\`, 1);`),
    body(`const key = \`\${row}_\${Date.now()}_\${col}\`; cells.set(key, 1);`),
    body(`const id = \`\${row}:\${Math.random()}:\${col}\`; cells.set(id, 1);`),
    body(
      `const dev = n > 0 ? n : BigInt(n); cells.set(\`\${dev.toString()}:\${dev.toString()}\`, 1);`,
    ),
    body(`cells.set(\`\${row}\${col}\`, 1);`),
    body(`cells.set(\`\${row} \${col}\`, 1);`),
    body(`cells.set(\`\${id}-\${n}\`, 1);`),
    body(`cells.set(\`\${row}-\${n}\`, 1);`),
    body(`cells.set(\`\${n}-\${row}\`, 1);`),
    body('cells.set(row, 1);'),
    body('cells.set(row + col, 1);'),
    body('cells.set([n, n].join("-"), 1);'),
    body(`const key = \`\${row}-\${col}\`; console.log(key);`),
    body(`const notes = new Array<string>(); notes.push(\`\${row}-\${col}\`);`),
    body(`const log = { get(k: string) { return k; } }; log.get(\`\${row}-\${col}\`);`),
    body(`const seenByDay: Record<string, number> = {}; seenByDay[\`\${n}-\${n}\`] = 1;`),
    body('const list = [1]; list[n] = 2;'),
    body('cells.set(`${new Date()}-${n}`, 1);'),
    body('cells.set([row, , col].join("-"), 1);'),
    body('cells.set([...id, col].join("-"), 1);'),
  ].map((code) => typed(code)),
  invalid: [
    body(`cells.set(\`\${row.trim()}-\${col}\`, 1);`),
    body(`cells.set(\`\${row}-\${col}\`, 1);`),
    body(`cells.get(\`\${row}-\${col}\`);`),
    body(`cells.has(\`\${row}_\${col}\`);`),
    body(`cells.delete(\`\${row}:\${col}\`);`),
    body(`seen.add(\`\${row}|\${col}\`);`),
    body('seen.has(row + ":" + col);'),
    body('cells.set([row, col].join("-"), 1);'),
    body('cells.set([row, col].join(), 1);'),
    body(`const key = \`\${row}-\${col}\`; cells.set(key, 1);`),
    body(`cells.set(\`\${obj}-\${n}\`, 1);`),
    body(`cells.set(\`\${row.toString()}:\${col.toString()}\`, 1);`),
    body(`const groups: Record<string, number> = {}; groups[\`\${row}/\${col}\`] = 1;`),
    body(`const groups: Record<string, number> = {}; groups[\`\${row}/\${col}\`] ??= 1;`),
  ].map((code) => typed(code, ERROR)),
});

tester.run('no-ambiguous-lookup-key on tables of ids and NUL delimiters', rule, {
  valid: [
    body('cells.set(`${row}\\0${col}`, 1);'),
    body('seen.add([row, col].join("\\0"));'),
    body("const RULES = new Set(['a/b']); RULES.has(`${row}/${col}`);"),
    body('const chosen = new Set(id.split(",")); chosen.has(`${row}/${col}`);'),
    body("const byId = new Map([['a/b', 1]]); byId.get(`${row}/${col}`);"),
    body('const types = new Set<string>(); types.add(row); types.has(`${col}.${row}`);'),
    body(
      'const types = new Set<string>(); types.add(own()); types.has(`${col}.${row}`); function own() { return row; }',
    ),
    body(
      'let a = `${row}/${col}`; let b = a; let c = b; let d = c; let e = d; const types = new Set<string>(); types.add(e); types.has(`${col}/${row}`);',
    ),
    body(
      'const types = new Set<string>(); types.add(row); Object.freeze(types); types.has(`${col}.${row}`);',
    ),
  ].map((code) => typed(code)),
  invalid: [
    body('const joined = new Set([`${row}/${col}`]); joined.has(`${col}/${row}`);'),
    body(
      'const keys = [`${row}/${col}`]; const joined = new Set(keys); joined.has(`${col}/${row}`);',
    ),
    body(
      'const types = new Set<string>(); types.add(own()); types.has(`${col}/${row}`); function own() { return `${row}/${col}`; }',
    ),
    body('const types = new Set<string>(); types.add(String(row)); types.has(`${col}/${row}`);'),
    body(
      'declare function own(): string; const types = new Set<string>(); types.add(own()); types.has(`${col}/${row}`);',
    ),
    body('let types = new Set<string>(); types.add(row); types.has(`${col}/${row}`);'),
    body('const types = load(); types.has(`${col}/${row}`); function load() { return seen; }'),
    body('const box = { types: new Set<string>() }; box.types.has(`${col}/${row}`);'),
    'export function run(types: Set<string>, row: string, col: string) { types.has(`${col}/${row}`); }',
    'export function run(row: string, col: string) { return kept.has(`${col}/${row}`); }\ndeclare global { var kept: Set<string>; }',
    ...[
      'fill(types)',
      'registry.fill(types)',
      'Object.assign(types, {})',
      'load().fill(types)',
    ].map((handOver) =>
      body(
        `const types = new Set<string>(); types.add(row); ${handOver}; types.has(\`\${col}/\${row}\`);`,
      ),
    ),
  ].map((code) => typed(code, [{ messageId: 'ambiguousKey' }])),
});

typescriptRuleTester().run('no-ambiguous-lookup-key without types', rule, {
  valid: [{ code: 'const groups = {}; groups[`${row}/${col}`] = 1;' }],
  invalid: [],
});

const STEP = [
  'type Flags = Map<string, boolean>;',
  'type Owner = { key: string };',
  'export function step(flags: Flags, owner: Owner, field: string) {',
  '  const key = `${String(owner.key)}.${field}`;',
  '  flags.set(key, true);',
  '  return { key };',
  '}',
].join('\n');
const ROOTS = [
  'export function roots(flags: Flags) {',
  "  return [...flags].map(([key]) => key.split('.')[0]);",
  '}',
].join('\n');

const CALLS = [
  'export function run(owner: Owner, field: string) {',
  '  const all: Flags = new Map();',
  '  step(all, owner, field);',
  '  roots(all);',
  '}',
].join('\n');

function path(step: string, reader: string): string {
  return `${step}\n${reader}\n${CALLS}`;
}

tester.run('no-ambiguous-lookup-key on paths that their readers split', rule, {
  valid: [
    path(STEP, ROOTS),
    path(STEP, ROOTS.replace('[...flags]', '[...flags.keys()]').replace('[key]', 'key')),
    path(STEP, ROOTS.replace('[...flags]', '[...flags.entries()]')),
    path(
      STEP.replace('String(owner.key)', 'owner.key').replace('{ key }', '{ key: key }'),
      "export function roots(flags: Flags) { for (const [key] of flags) { key.split('.'); } }",
    ),
    path(
      STEP.replace('flags: Flags, ', '').replace(
        'export function step',
        'const flags = new Map<string, boolean>();\nexport function step',
      ),
      "export function roots() { for (const key of flags.keys()) { key.split('.'); } }",
    ),
  ].map((code) => typed(code)),
  invalid: [
    STEP,
    path(STEP, ROOTS.replace("split('.')", "split('/')")),
    `${STEP}\n${ROOTS}`,
    path(STEP, ROOTS).replace('roots(all)', 'roots(new Map())'),
    path(STEP, 'export function roots(flags: Flags) { flags.forEach((value) => String(value)); }'),
    path(STEP, ROOTS.replace('([key])', '([, key])').replace('key.split', 'String(key).split')),
    path(STEP, "export function parts(text: string) { return text.split('.'); }"),
    path(STEP, ROOTS.replace('([key])', '([, key])')),
    path(STEP, ROOTS.replace('[...flags]', '[...missing]')),
    path(STEP, ROOTS.replace('[...flags]', '[...flags.values()]')),
    path(STEP, 'const text = "a.b"; export const parts = text.split(".");'),
    path(STEP, 'import text from "./text"; export const parts = text.split(".");'),
    path(STEP, 'export function parts() { return parts.split("."); }'),
    path(
      STEP,
      'export function roots(flags: string[]) { flags.forEach((flag) => flag.split(".")); }',
    ),
    path(
      STEP,
      'export const again = [roots];\nexport function roots(flags: Flags) { return [...flags].map(([key]) => key.split(".")); }',
    ).replace('  roots(all);\n', ''),
    path(STEP, 'each((flags: Flags) => [...flags].map(([key]) => key.split(".")));'),
    path(
      STEP.replace('flags.set(key, true)', 'flags.set(`${String(owner.key)}.${field}`, true)'),
      ROOTS,
    ),
    path(STEP.replace('return { key };', 'return { path: key };'), ROOTS),
    path(STEP.replace('return { key };', ''), ROOTS),
    path(STEP.replace('owner: Owner', 'owner: string').replace('owner.key', 'owner'), ROOTS),
  ].map((code) => typed(code, ERROR)),
});
