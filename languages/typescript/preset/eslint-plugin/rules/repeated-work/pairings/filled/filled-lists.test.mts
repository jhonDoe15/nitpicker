import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../no-filtered-positional-pairing.mts';

const PAIR = 'return sources.map((source, at) => `${names[at]}${source}`);';
const FILTERED = "const names = text.split('\\n').filter((line) => line !== '');";

type Parts = { readonly names?: string; readonly after?: string; readonly pair?: string };

function filled(loop: string, { names = '', after = '', pair = PAIR }: Parts = {}): string {
  return [
    `export function load(text: string${names === '' ? ', names: string[]' : ''}): string[] {`,
    `  ${names}`,
    '  const sources: string[] = [];',
    '  const errors: string[] = [];',
    `  ${loop}`,
    `  ${after}`,
    `  ${pair}`,
    '}',
  ].join('\n');
}

function each(body: string, head = 'for (const name of names)'): string {
  return `${head} { const file = parse(name); ${body} }`;
}

const RECORDED = 'if (file === undefined) { errors.push(name); continue; } sources.push(file);';
const SKIPPED = 'if (file === undefined) { continue; } sources.push(file);';
const FLAGGED = 'if (!file) { ok = false; continue; } sources.push(file);';
const FAILED = 'if (file) { sources.push(file); } else { failed = true; }';
const LEFT = 'if (!file) { continue outer; } sources.push(file);';
const STEPPED = { names: FILTERED };
const LEAVE = 'if (errors.length > 0) { fail(errors); }';
const THROW = 'throw new Error(errors.join());';
const COUNTED = 'for (let at = 0; at < names.length; at += 1)';
const INDEXED = 'return names.map((name, at) => name + sources[at]);';
const LOOPED =
  'for (let at = 0; at < names.length; at++) { use(names[at], sources[at]); } return names;';

const SILENT = [
  filled('const add = (name) => { sources.push(name); }; names.map(add);'),
  filled(each(RECORDED), { names: FILTERED, after: LEAVE }),
  filled(each(RECORDED), { after: LEAVE }),
  filled(each(RECORDED), { after: LEAVE, pair: INDEXED }),
  filled(each(RECORDED), { after: LEAVE, pair: LOOPED }),
  filled(each(RECORDED), { after: `if (errors.length !== 0) ${THROW}` }),
  filled(each(RECORDED), { after: `if (strict || errors.length >= 1) ${THROW}` }),
  filled(each(RECORDED), {
    after: `log(sources.length, errors.length); if (errors.length) ${THROW}`,
  }),
  filled(each(RECORDED, 'for (const [at, name] of names.entries())'), {
    names: FILTERED,
    after: LEAVE,
  }),
  filled(each('if (file !== undefined) { sources.push(file); } else { errors.push(name); }'), {
    after: LEAVE,
  }),
  filled(each('if (file === undefined) { errors.push(name); } else { sources.push(file); }'), {
    after: LEAVE,
  }),
  filled(each('if (file === undefined) errors.push(name); else sources.push(file);'), {
    after: LEAVE,
  }),
  filled(each('if (file === undefined) { throw new Error(name); } sources.push(file);'), {
    names: FILTERED,
  }),
  filled(each('if (file !== undefined) { sources.push(file); } else { return []; }'), {
    names: FILTERED,
  }),
  filled(each('if (file !== undefined) { sources.push(file); } else { process.exit(1); }'), {
    names: FILTERED,
  }),
  filled(each('sources.push(file);'), { names: FILTERED }),
  filled(each('sources.push(file);', COUNTED), { names: FILTERED }),
  filled('names.forEach((name) => { sources.push(parse(name)); });', { names: FILTERED }),
  filled(
    'names.forEach((name) => { const file = parse(name); if (!file) { errors.push(name); return; } sources.push(file); });',
    { names: FILTERED, after: LEAVE },
  ),
  filled(each('for (const part of file) { if (!part) continue; use(part); } sources.push(file);'), {
    names: FILTERED,
  }),
  filled(each('file.forEach((part) => { return use(part); }); sources.push(file);'), {
    names: FILTERED,
  }),
  filled(each('sources.push(file); if (file.last) continue; use(file);'), { names: FILTERED }),
  filled(each(SKIPPED), { after: 'if (sources.length !== names.length) return [];' }),
  filled(each(SKIPPED), { pair: `if (sources.length === names.length) { ${PAIR} } return [];` }),
  filled(each(SKIPPED), { after: 'if (sources.length < names.length) return [];' }),
  filled(each(SKIPPED), { after: 'if (names.length > sources.length) return [];' }),
  filled(each(SKIPPED), {
    after: 'if (sources.length == names.length) use(text); else return [];',
  }),
  filled(each(SKIPPED), { after: 'assert(sources.length === names.length);' }),
  filled(each(SKIPPED), { after: 'assert.strictEqual(sources.length, names.length);' }),
  filled(each(SKIPPED), {
    pair: 'return sources.length === names.length ? sources.map((source, at) => names[at] + source) : [];',
  }),
  filled(each(SKIPPED), {
    pair: 'return sources.length === names.length && sources.map((source, at) => names[at] + source);',
  }),
  filled(each(SKIPPED), {
    pair: 'return sources.length !== names.length || sources.map((source, at) => names[at] + source);',
  }),
  filled(each(RECORDED), { pair: `if (errors.length === 0) { ${PAIR} } return [];` }),
  filled(each(RECORDED), { pair: `if (!errors.length && strict) { ${PAIR} } return [];` }),
  filled(each(RECORDED), { pair: `if (0 < errors.length) { log(errors); } else { ${PAIR} }` }),
  filled(each(RECORDED), { after: 'if (errors.length < 1) { use(text); } else { return []; }' }),
  filled(`let ok = true; ${each(FLAGGED)}`, { after: 'if (!ok) { return []; }' }),
  filled(`let ok = true; ${each(FLAGGED)}`, { pair: `if (ok === true) { ${PAIR} } return [];` }),
  filled(`let failed = false; ${each(FAILED)}`, { after: `if (failed) ${THROW}` }),
  filled(
    `outer: for (const names of all) { const sources = []; ${each(LEFT)} use(zip(names, sources)); }`,
  ),
  filled(`outer: ${each('sources.push(file);')}`, { names: FILTERED }),
  filled(each('sources.push(file, file);'), { pair: INDEXED }),
  filled(each(SKIPPED, 'for (const name of others)'), { pair: INDEXED }),
  filled(each(SKIPPED), { after: 'sources.push(text);' }),
  filled(each(SKIPPED), { after: 'names.shift();' }),
  filled(`for (const text of all) { ${each(SKIPPED)} }`),
  filled(each(SKIPPED, 'for (const name of text.split(","))')),
  filled(each(SKIPPED, 'for (let at = 1; at < names.length; at++)')),
  filled(each(SKIPPED, 'while (names.length > 0)')),
  filled(each('try { sources.push(file); } catch { use(name); }')),
  filled('const all = names.map((name) => { sources.push(parse(name)); return name; });'),
  'export function f(from: number, to: number, all: number[], text: string) { const cuts = all.filter((at) => text[at] === ","); return [from - 1, ...cuts].map((cut, index) => ({ from: cut + 1, to: cuts[index] ?? to })); }',
  'import { zip } from "lodash"; export function f(all: number[]) { const cuts = all.filter(Boolean); return zip(cuts, [...cuts, 0]); }',
];

const CALLED = 'names.forEach((name) => { const file = parse(name);';

function compared(guard: string, test: string): string {
  return `export function same(rows: Row[], page: Page, others: Row[]) { const kept = rows.filter((row) => row.ok); return ${guard} && kept.every((row, at) => ${test}); }`;
}

const SAME_COUNT = 'kept.length === page.rows.length';

const REPORTED: readonly (readonly [string, string?])[] = [
  [filled(each(SKIPPED))],
  [filled(each(SKIPPED), { names: FILTERED })],
  [filled(each(SKIPPED), { pair: INDEXED })],
  [filled(each(SKIPPED), { pair: LOOPED })],
  [filled(each(SKIPPED), { pair: 'return zip(names, sources);' })],
  [filled(each(SKIPPED, 'for (const [at, name] of names.entries())'))],
  [filled(each(SKIPPED, COUNTED))],
  [filled('names.forEach((name) => { if (!name) { return; } sources.push(parse(name)); });')],
  [filled(each('if (file !== undefined) { sources.push(file); }'))],
  [filled(each('if (file !== undefined) sources.push(file);'))],
  [filled(each('if (file !== undefined) { sources.push(file); } else { log(name); }'))],
  [filled(each('if (file) { sources.push(file); } else { continue; }'))],
  [filled(each('if (name) { if (file) { sources.push(file); } else { return []; } }'))],
  [filled(`${CALLED} if (file) { sources.push(file); } else { return; } });`)],
  [filled(`${CALLED} if (file) sources.push(file); else return; });`)],
  [
    filled(
      `outer: ${each('for (const part of file) { if (!part) continue outer; } sources.push(file);')}`,
    ),
  ],
  [
    filled(each('sources.push(file);', 'for (let at = 0; at < names.length; at += 2)'), STEPPED),
    'names',
  ],
  [
    filled(
      each('if (!file) at++; sources.push(file);', 'for (let at = 0; at < names.length; at++)'),
      STEPPED,
    ),
    'names',
  ],
  [filled(each(SKIPPED), { pair: `if (sources.length > names.length) { ${PAIR} } return [];` })],
  [filled(each(SKIPPED), { pair: `if (sources.length === 0) { ${PAIR} } return [];` })],
  [filled(each(SKIPPED), { pair: `if (sources.length !== names.length) { ${PAIR} } return [];` })],
  [filled(each(SKIPPED), { after: 'check(sources.length === names.length);' })],
  [filled(each(RECORDED), { pair: `if (errors.length > 0) { ${PAIR} } return [];` })],
  [filled(`let ok = true; ${each(FLAGGED)}`, { after: 'if (ok) { return []; }' })],
  [filled(`let ok = true; ${each(FLAGGED)}`)],
  [filled(`let ok = true; ${each(FLAGGED)} ok = true;`, { after: 'if (!ok) { return []; }' })],
  [filled(`let ok = false; ${each(FLAGGED)}`, { after: 'if (!ok) { return []; }' })],
  [filled(each(RECORDED))],
  [filled(each(RECORDED), { after: 'if (errors.length > 0) { log(errors); }' })],
  [filled(each(RECORDED), { after: `if (errors.length > 3) ${THROW}` })],
  [filled(each(SKIPPED), { pair: PAIR.replace(';', ' ?? [];') })],
  [compared(SAME_COUNT, 'isSame(row, page.rows[at])'), 'kept'],
  [compared(SAME_COUNT, 'row !== page.rows[at]'), 'kept'],
  [compared('kept.length === others.length', 'row === page.rows[at]'), 'kept'],
  [compared('page.isReady', 'row === page.rows[at]'), 'kept'],
  [filled(each(RECORDED), { after: `if (errors.length instanceof Object) ${THROW}` })],
  [
    filled(each(SKIPPED), {
      pair: `if (${PAIR.slice('return '.length, -1)}.length > 0) {} return [];`,
    }),
  ],
  [filled(`let count = 0; ${each('if (!file) { count = 1; continue; } sources.push(file);')}`)],
  [filled(`let count = 0; ${each('if (!file) { count += 1; continue; } sources.push(file);')}`)],
  [filled(`let ok; ${each(FLAGGED)}`, { after: 'if (!ok) { return []; }' })],
  [filled(each('if (!file) { text = name; continue; } sources.push(file);'))],
  [filled(each(RECORDED), { after: `if (errors.length === 0) ${THROW}` })],
  [filled(each(RECORDED), { after: `if (errors.length > 0 && strict) ${THROW}` })],
  [filled(each(RECORDED), { after: `if (others.length > 0) ${THROW}` })],
  [filled(each(RECORDED), { after: `if (strict) { if (errors.length > 0) ${THROW} }` })],
  [filled(each(RECORDED), { after: `errors.length = 0; if (errors.length > 0) ${THROW}` })],
  [filled(each(`if (errors.length > 0) ${THROW} ${RECORDED}`))],
  [filled(each(`if (!name) { continue; } ${RECORDED}`), { after: LEAVE })],
  [filled(each('if (!file) { log(name); continue; } sources.push(file);'), { after: LEAVE })],
  [filled(each('if (!file) { others[0].push(name); continue; } sources.push(file);'))],
  [
    'export function f(all: number[], text: string) { const cuts = all.filter((at) => text[at] === ","); return [0, ...all].map((cut, index) => [cut, cuts[index]]); }',
    'cuts',
  ],
];

typescriptRuleTester().run('no-filtered-positional-pairing on lists a loop fills', rule, {
  valid: [...SILENT, compared(SAME_COUNT, 'row === page.rows[at]')],
  invalid: REPORTED.map(([code, list = 'sources']) => ({
    code,
    errors: [{ messageId: 'filteredPairing', data: { filtered: list } }],
  })),
});
