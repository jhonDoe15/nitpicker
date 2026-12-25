import { afterAll } from 'vitest';
import { typedCases } from '../../../../../test-support/typed-cases.mts';
import { rule } from '../../no-costly-collection-form.mts';
import { wrapped } from './test-support/extreme-cases.mts';

const { tester, cleanup, typed } = typedCases('nitpicker-extreme-declines-', { lib: ['ES2023'] });
afterAll(cleanup);

const COPY = '[...rows]';

function declined(prelude: string, statements: string) {
  return {
    ...typed(wrapped('rows: Row[]', '0').replace('return 0;', `${prelude} ${statements}`)),
    errors: [{ messageId: 'sortForExtreme' }],
  };
}

function declines(body: string, params = 'rows: Row[]') {
  return { ...typed(wrapped(params, body)), errors: [{ messageId: 'sortForExtreme' }] };
}

function suggests(code: { setup: string; body: string; output: string }, params = 'rows: Row[]') {
  const { setup, body, output } = code;
  const source = (expression: string) =>
    wrapped(params, '0').replace('return 0;', `${setup} return ${expression};`);
  return {
    ...typed(source(body)),
    errors: [
      {
        messageId: 'sortForExtreme',
        suggestions: [{ messageId: 'useReduce', output: source(output) }],
      },
    ],
  };
}

const BY_T = 'a.t - b.t';

function comparing(comparator: string, end = '.at(0)') {
  return declines(`${COPY}.sort(${comparator})${end}`);
}

tester.run('no-costly-collection-form reduce suggestion declines', rule, {
  valid: [],
  invalid: [
    declines(`${COPY}.sort(byTime)[0].id`),
    {
      ...typed(
        wrapped('rows: Row[]', '0').replace(
          'return 0;',
          `const [first] = ${COPY}.sort(byTime); return first;`,
        ),
      ),
      errors: [{ messageId: 'sortForExtreme' }],
    },
    comparing('(a, b) => a.t > b.t'),
    comparing('(a, b) => a.t - calls'),
    comparing('(a, b) => a.t - b.t - calls'),
    comparing('(a, b) => a.t * 2 - b.t'),
    comparing('(a, b) => { calls++; return a.t - b.t; }'),
    comparing('(a, b) => { const d = a.t - b.t; return d; }'),
    comparing('(a, b, c) => a.t - b.t'),
    comparing('(a) => a.t'),
    comparing('(a, b) => a.id.trim().length - b.id.trim().length'),
    declines('[...rows].sort((a, b) => a.t - b.t).at(0)', 'rows: { t: number; note: unknown }[]'),
    comparing('(a, b) => a.t - b.id.length'),
    comparing('(a, b) => a.id.length - b.t'),
    comparing('(a, b) => byTime(a, b)'),
    comparing('(a, b) => (a.t < b.t ? -1 : 1)'),
    comparing('(a, b) => a.tag?.length - b.tag?.length'),
    comparing('(a, b) => a.t - b.t || a.id.length - calls'),
    comparing("(a, b) => a.id.localeCompare(b.id, 'en')"),
    comparing('(a, b) => a.id.localeCompare()'),
    comparing('(a, b) => a.t - a.t'),
    comparing('function (a, b) { return a.t - b.t; }'),
    comparing('async (a, b) => a.t - b.t'),
    comparing('noisy'),
    comparing('byTime.bind(null)'),
    comparing('compareImported'),
    comparing('byTime, 1'),
    declines('repo.filter().sort(byTime).at(0)', 'repo: { filter(): Row[] }'),
    declines('repo.slice().sort(byTime).at(0)', 'repo: { slice(): Row[] }'),
    declines('repo.map().sort(byTime).at(0)', 'repo: { map(): Row[] }'),
    declines('repo.concat().sort(byTime).at(0)', 'repo: { concat(): Row[] }'),
    declines('repo.split().sort(byTime).at(0)', 'repo: { split(): Row[] }'),
    declines('repo.filter().sort(byTime).at(0)', 'repo: any'),
    declines('rows.filter().sort(byTime).at(0)', 'rows: Float64Array & { filter(): Row[] }'),
    declines('rows.sort((a, b) => a.t - b.t)[0]?.id'),
    declines('rows.sort(byTime).shift()'),
    declines('rows.sort(byTime).at(-1)'),
    declines(`${COPY}.sort(byTime).at(0)`, 'rows: (Row | undefined)[]'),
    declines(`${COPY}.sort(byTime).at(0)`, 'rows: any[]'),
    declines(`${COPY}.sort().at(0)`, 'rows: number[]'),
    declines(`${COPY}.sort().at(0)`, 'rows: Date[]'),
    declines(`${COPY}.sort().at(0)`, 'rows: (string | number)[]'),
    declines(`${COPY}.sort().at(0)`, 'rows: Row[]'),
    declines('rows.toSorted((a, b) => a - b).at(0)', 'rows: Float64Array'),
    declines('Float64Array.from(rows).sort().at(0)', 'rows: number[]'),
    declines('new Float64Array(rows).toSorted().at(0)', 'rows: number[]'),
    declines(`(${COPY} as Row[]).sort(byTime).at(0)`),
    declines(`${COPY} /* c */ .sort(byTime).at(0)`),
    declines(`${COPY}.sort(/* c */ byTime).at(0)`),
    declines('repo[method]().sort(byTime).at(0)', 'repo: any, method: string'),
    declines('repo.list.load().sort(byTime).at(0)', 'repo: { list: { load(): Row[] } }'),
    declines(`${COPY}.sort?.(byTime)[0]`),
    declines(`${COPY}.sort(byTime)?.[0]`),
    declines(`${COPY}.sort(byTime)?.at(0)`),
    declines(`${COPY}.sort(byTime).at?.(0)`),
    declines(`(${COPY}.sort(byTime) as Row[])[0]`),
    declined('', `const [{ t }] = ${COPY}.sort(byTime); return t;`),
    declined('', `const [first]: Row[] = ${COPY}.sort(byTime); return first;`),
    declined('declare function byX(a: Row, b: Row): number;', `return ${COPY}.sort(byX).at(0);`),
    declined(
      'function* byX(a: Row, b: Row) { return a.t - b.t; }',
      `return ${COPY}.sort(byX).at(0);`,
    ),
    declined('let byX = (a: Row, b: Row) => a.t - b.t;', `return ${COPY}.sort(byX).at(0);`),
    declined(
      'const byX = function (a: Row, b: Row) { return a.t - b.t; };',
      `return ${COPY}.sort(byX).at(0);`,
    ),
    suggests({
      setup: `const byAge = (a: Row, b: Row) => ${BY_T};`,
      body: `${COPY}.sort(byAge).at(0)`,
      output: `${COPY}.reduce<Row | undefined>((best, candidate) => (best === undefined || byAge(candidate, best) < 0 ? candidate : best), undefined)`,
    }),
    suggests({
      setup: `const candidate = (a: Row, b: Row) => ${BY_T};`,
      body: `${COPY}.sort(candidate).at(0)`,
      output: `${COPY}.reduce<Row | undefined>((best, next) => (best === undefined || candidate(next, best) < 0 ? next : best), undefined)`,
    }),
    suggests({
      setup: `function best(a: Row, b: Row) { return ${BY_T}; }`,
      body: `${COPY}.sort(best).at(0)`,
      output: `${COPY}.reduce<Row | undefined>((top, candidate) => (top === undefined || best(candidate, top) < 0 ? candidate : top), undefined)`,
    }),
    suggests(
      {
        setup: '',
        body: '[...handlers].sort((a, b) => a.t - b.t).at(0)?.()',
        output:
          '[...handlers].reduce<{ (): void; t: number; } | undefined>((b, a) => (b === undefined || a.t - b.t < 0 ? a : b), undefined)?.()',
      },
      'handlers: ({ (): void; t: number })[]',
    ),
  ].filter((test) => test.code.length > 0),
});
