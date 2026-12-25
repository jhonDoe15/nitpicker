import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import {
  reported,
  silent,
} from '../../collections/costly-forms/forms/test-support/marked-cases.mts';
import { rule } from '../reusable-object-per-call.mts';

const tester = typescriptRuleTester();
const ZOD = "import { z } from 'zod';";
const parsed = (schema: string) =>
  `${ZOD}\nexport function read(body: unknown) { return ${schema}.parse(body); }`;

tester.run('reusable-object-per-call: parts that change between calls', rule, {
  valid: [
    silent('a date of now', parsed('z.object({ at: z.date().max(new Date()) })')),
    silent('a time of now', parsed('z.object({ at: z.number().max(Date.now()) })')),
    silent(
      'a message translated by an imported function',
      `import { t } from './i18n';\n${parsed("z.object({ name: z.string().min(1, t('missing')) })")}`,
    ),
    silent(
      'a limit that the file sets again',
      `let limit = 1;\nexport const raise = () => { limit += 1; };\n${parsed(
        'z.object({ count: z.number().max(limit) })',
      )}`,
    ),
    silent(
      'a schema built by a function that only start-up calls',
      `${ZOD}
function build() { z.object({ id: z.string() }).parse(seed); }
build();`,
    ),
    silent(
      'a parameter that hides the import',
      `import _ from 'lodash';
export const run = (_: Engine) => _.template('a');`,
    ),
    silent(
      'a plugin added to the parser before it renders',
      `import MarkdownIt from 'markdown-it';
import anchor from 'anchor';
export const html = (text: string) => new MarkdownIt().use(anchor).render(text);`,
    ),
    silent(
      'the locale of each element',
      `export const show = (rows: Row[]) =>
  rows.map((row) => row.total.toLocaleString(row.locale, { style: 'percent' }));`,
    ),
    silent(
      'labels made when the file loads',
      `export const LABELS = TOTALS.map((total) => total.toLocaleString('en', { style: 'percent' }));`,
    ),
    silent(
      'a loop over a short list of the file',
      `const DAYS = [1, 2, 3];
export function names() {
  for (const day of DAYS) print(at(day).toLocaleDateString('en', { weekday: 'long' }));
}`,
    ),
    silent(
      'a callback that runs later, not for each element',
      `export const later = (rows: Row[], total: number) =>
  rows.map((row) => () => total.toLocaleString('en', { style: 'percent' }));`,
    ),
  ],
  invalid: [],
});

const built = { messageId: 'builtPerCall', data: { type: 'z.object' } };
const SCHEMA = '«z.object({ id: z.string() })';
const PLAIN = SCHEMA.replace('«', '');
const EXPRESS = "import type { Request, Response } from 'express';";

tester.run('reusable-object-per-call: a schema where the file shows that it is built again', rule, {
  valid: [
    silent(
      'a function that nothing shows to be called twice',
      `${ZOD}\nexport function read(body: unknown) { return ${PLAIN}.parse(body); }`,
    ),
    silent(
      'a function that only other ordinary functions call',
      `${ZOD}
const read = (body: unknown) => ${PLAIN}.parse(body);
export const load = (body: unknown) => read(body);`,
    ),
    silent(
      'a set-up function whose handler parses',
      `${ZOD}
export function register(router: Router) {
  const order = ${PLAIN};
  router.on('order', (body: unknown) => order.parse(body));
}`,
    ),
    silent(
      'the schema sits below useMemo in a hook',
      `import { useMemo } from 'react';
${ZOD}
export const useOrder = (body: unknown) => useMemo(() => [1].concat(body).map(() => ${PLAIN}.parse(body)), [body]);`,
    ),
    silent(
      'an effect that runs when the component mounts',
      `import { useEffect } from 'react';
${ZOD}
export function useOrder(body: unknown) {
  useEffect(() => { send(${PLAIN}.parse(body)); }, []);
}`,
    ),
  ],
  invalid: [
    reported(
      'a handler that also reads the process settings',
      `${ZOD}
${EXPRESS}
export function page(request: Request, response: Response) {
  if (process.env.NODE_ENV !== 'test') response.send(${SCHEMA}.parse(request.body));
}`,
      built,
    ),
    reported(
      'a request handler',
      `${ZOD}
${EXPRESS}
export function page(request: Request, response: Response) { response.send(${SCHEMA}.parse(request.body)); }`,
      built,
    ),
    reported(
      'a function that a handler reaches',
      `${ZOD}
${EXPRESS}
const read = (body: unknown) => ${SCHEMA}.parse(body);
const load = (body: unknown) => read(body);
export function page(request: Request, response: Response) { response.send(load(request.body)); }`,
      built,
    ),
    reported(
      'a loop',
      `${ZOD}
export function read(bodies: unknown[]) {
  for (const body of bodies) print(${SCHEMA}.parse(body));
}`,
      built,
    ),
    reported(
      'a list callback',
      `${ZOD}\nexport const read = (bodies: unknown[]) => bodies.map((body) => ${SCHEMA}.parse(body));`,
      built,
    ),
    {
      ...reported(
        'a component',
        `${ZOD}
export function Order({ body }: Props) { const order = ${SCHEMA}.parse(body); return <b>{order.id}</b>; }`,
        built,
      ),
      filename: '/repo/src/main/features/orders/order.tsx',
    },
    reported(
      'a hook, with a type read from the schema',
      `import { useState } from 'react';
${ZOD}
export function useOrder(body: unknown) {
  const order = ${SCHEMA};
  return order.parse(body) as z.infer<typeof order>;
}`,
      built,
    ),
  ],
});

const perItem = {
  messageId: 'localePerItem',
  data: { method: 'toLocaleString', formatter: 'Intl.NumberFormat' },
};
const PERCENT = "{ style: 'percent' }";

tester.run('reusable-object-per-call: lists that stay short and calls that end a loop', rule, {
  valid: [
    silent(
      'seven turns of a counted loop',
      `export function days(at: Date[]) {
  for (let i = 0; i < 7; i++) show(at[i].toLocaleString('en', ${PERCENT}));
}`,
    ),
    silent(
      'a countdown of twelve',
      `export function months(at: Date[]) {
  for (let i = 11; i >= 0; i--) show(at[i].toLocaleString('en', ${PERCENT}));
}`,
    ),
    silent(
      'lists made with a short length',
      `const MONTHS = 12;
export const all = (at: number) => [
  [...Array(7)].map((_, i) => i.toLocaleString('en', ${PERCENT})),
  [...Array(MONTHS).keys()].map((i) => i.toLocaleString('en', ${PERCENT})),
  Array(12).fill(0).map((_, i) => i.toLocaleString('en', ${PERCENT})),
  new Array(7).fill(null).map((_, i) => i.toLocaleString('en', ${PERCENT})),
  Array.from({ length: MONTHS }).map((_, i) => i.toLocaleString('en', ${PERCENT})),
  Object.keys({ a: 1, b: 2 }).map((key) => key.toLocaleString('en', ${PERCENT})),
];`,
    ),
    silent(
      'the first five',
      `export const top = (all: number[]) => all.slice(0, 5).map((x) => x.toLocaleString('en', ${PERCENT}));`,
    ),
    silent(
      'the call leaves the loop',
      `export function first(all: Row[]) {
  for (const row of all) if (row.ok) return row.total.toLocaleString('en', ${PERCENT});
  for (const row of all) if (row.bad) throw new Error(row.total.toLocaleString('en', ${PERCENT}));
}`,
    ),
    silent(
      'options of another library',
      `import { DateTime } from 'luxon';
export const show = (all: DateTime[]) =>
  all.map((at) => at.toLocaleString(DateTime.DATETIME_MED, { locale: 'en' }));`,
    ),
  ],
  invalid: [
    reported(
      'option names written as strings',
      `export const show = (all: number[]) => all.map((x) => «x.toLocaleString('en', { 'style': 'percent' }));`,
      perItem,
    ),
    reported(
      'a counted loop over a list',
      `export function all(rows: number[]) {
  for (let i = 0; i < rows.length; i++) show(«rows[i].toLocaleString('en', ${PERCENT}));
}`,
      perItem,
    ),
  ],
});

const template = (type: string) => ({ messageId: 'builtPerCall', data: { type } });

tester.run('reusable-object-per-call: other ways to reach a template or a parser', rule, {
  valid: [],
  invalid: [
    reported(
      'a named import',
      `import { compile } from 'handlebars';
export const show = (data: object) => «compile('<p>{{a}}</p>')(data);`,
      template('Handlebars.compile'),
    ),
    reported(
      'a lodash function of its own module',
      `import template from 'lodash/template';
export const show = (data: object) => «template('a')(data);`,
      template('_.template'),
    ),
    reported(
      'a parser made without new',
      `import MarkdownIt from 'markdown-it';
export const show = (text: string) => «MarkdownIt({ html: true }).render(text);`,
      template('MarkdownIt'),
    ),
  ],
});
