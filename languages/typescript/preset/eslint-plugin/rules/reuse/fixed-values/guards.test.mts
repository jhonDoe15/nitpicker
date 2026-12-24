import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { silent } from '../../collections/costly-forms/forms/marked-cases.mts';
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
