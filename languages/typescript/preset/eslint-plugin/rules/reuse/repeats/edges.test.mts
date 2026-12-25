import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../reusable-object-per-call.mts';

const tester = typescriptRuleTester();
const OPTIONS = "{ style: 'percent' }";
const SHOW = `x.toLocaleString('en', ${OPTIONS})`;
const inside = (body: string) => `export function show(x: number, rows: number[]) {\n${body}\n}`;
const mapped = (list: string) => inside(`return ${list}.map((x) => ${SHOW});`);
const counted = (head: string) => inside(`for (${head}) print(${SHOW});`);
const flagged = (code: string, filename = '/repo/src/main/orders.ts') => ({
  code,
  filename,
  errors: 1,
});
const view = (code: string) => flagged(code, '/repo/src/main/order.tsx');

tester.run('reusable-object-per-call: what counts as a short list', rule, {
  valid: [
    mapped('rows.slice(0, 2).slice()'),
    mapped('[1, 2].slice(start)'),
    mapped('Array.from([1, 2])'),
    mapped('Array.from({ other: 1, length: 5 })'),
    counted('let i = 0; i <= 3; i += 1'),
  ],
  invalid: [
    flagged(mapped('rows.slice()')),
    flagged(mapped('rows.slice(2)')),
    flagged(mapped('[...rows, 1]')),
    flagged(mapped('Array.from(rows)')),
    flagged(mapped('Array.from({ other: 1 })')),
    flagged(mapped('Object.keys()')),
    flagged(mapped('make()')),
    flagged(mapped('rows[pick]()')),
    flagged(mapped('new Array()')),
    flagged(counted('i = 0; i < 3; i++')),
    flagged(counted('let i = 0; more(i); i++')),
    flagged(counted('let i; i < 3; i++')),
    flagged(counted('let i = 0; i < rows.length; i++')),
    flagged(counted('let i = 0; i != 3; i++')),
  ],
});

tester.run('reusable-object-per-call: what repeats a locale call', rule, {
  valid: [
    inside(`return rows[pick]((x) => ${SHOW});`),
    inside(`const byName = (x: number) => ${SHOW};\nrows[pick](byName);`),
    inside(`return other.from(rows, (x) => ${SHOW});`),
    inside(`return a.from(rows, (x) => ${SHOW});`),
    inside(`for (const x of rows) print(x.toLocaleString(['en', x], ${OPTIONS}));`),
    inside(`for (const x of rows) print(x.toLocaleString(pick(x), ${OPTIONS}));`),
    inside(`for (const x of rows) print(x.toLocaleString(x.locales[0], ${OPTIONS}));`),
    inside(`for (const x of rows) print(x.toLocaleString(...args, ${OPTIONS}));`),
    inside(`for (const x of rows) print(x[method]('en', ${OPTIONS}));`),
    inside(`for (const x of rows) print(x.toLocaleString('en', ...rest));`),
    inside(`for (const x of rows) print(x.toLocaleString('en', { ...base }));`),
    inside(`for (const x of rows) print(x.toLocaleString('en', { [key]: 'percent' }));`),
    inside(`for (const x of rows) print(x.toLocaleString('en', { ...base, style: 'x' }));`),
  ],
  invalid: [
    flagged(inside(`return Array.from(rows, (x) => ${SHOW});`)),
    flagged(inside(`for (const key in rows) print(${SHOW});`)),
    flagged(inside(`while (more()) print(${SHOW});`)),
    flagged(inside(`for (const x of rows) print(x.toLocaleString(['en', 'de'], ${OPTIONS}));`)),
    flagged(inside(`for (const x of rows) print(x.toLocaleString(user.locale, ${OPTIONS}));`)),
    flagged(inside(`for (const x of rows) print(x.toLocaleString(undefined, ${OPTIONS}));`)),
  ],
});
