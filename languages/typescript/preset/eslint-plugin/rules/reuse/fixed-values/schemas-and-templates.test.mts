import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { reported, silent } from '../../collections/costly-forms/forms/marked-cases.mts';
import { rule } from '../reusable-object-per-call.mts';

const tester = typescriptRuleTester();
const ZOD = "import { z } from 'zod';";
const built = (type: string) => ({ messageId: 'builtPerCall', data: { type } });

tester.run('reusable-object-per-call: schemas made of fixed parts', rule, {
  valid: [
    silent(
      'the schema is a constant of the file',
      `${ZOD}
const order = z.object({ id: z.string() });
export const read = (body: unknown) => order.parse(body);`,
    ),
    silent(
      'the schema reads a parameter',
      `${ZOD}
export function read(body: unknown, limit: number) {
  return z.object({ count: z.number().max(limit) }).parse(body);
}`,
    ),
    silent(
      'a check in the schema reads a parameter',
      `${ZOD}
export function read(body: unknown, taken: Set<string>) {
  return z.object({ name: z.string().refine((name) => !taken.has(name)) }).parse(body);
}`,
    ),
    silent(
      'the messages are translated for each call',
      `${ZOD}
export function read(body: unknown, t: Translate) {
  return z.object({ name: z.string().min(1, t('name.missing')) }).parse(body);
}`,
    ),
    silent(
      'a function that makes a schema',
      `${ZOD}
export function orderSchema() { return z.object({ id: z.string() }); }`,
    ),
    silent(
      'a part that refers to itself is read later',
      `${ZOD}
export const node = z.object({ children: z.lazy(() => z.array(z.object({ id: z.string() }))) });`,
    ),
    silent(
      'the schema of a tool is registered once',
      `${ZOD}
export function register(server: Server) {
  server.registerTool('add', { inputSchema: z.object({ a: z.number() }) }, add);
}`,
    ),
    silent(
      'one field, not an object',
      `${ZOD}
export const email = (value: unknown) => z.string().email().safeParse(value).success;`,
    ),
    silent(
      'the schema is kept by useMemo',
      `import { useMemo } from 'react';
${ZOD}
export function useOrder(body: unknown) {
  const order = useMemo(() => z.object({ id: z.string() }), []);
  return order.parse(body);
}`,
    ),
    silent(
      'z of another module',
      `import { z } from './geometry';
export const read = (body: unknown) => z.object({ id: 1 }).parse(body);`,
    ),
  ],
  invalid: [
    reported(
      'a schema used at once',
      `${ZOD}
export async function create(request: Request) {
  return «z.object({ id: z.string(), count: z.number().int() }).parse(await request.json());
}`,
      built('z.object'),
    ),
    reported(
      'a schema in a constant of the function',
      `${ZOD}
export function read(body: unknown) {
  const order = «z.object({ id: z.string() }).strict();
  const result = order.safeParse(body);
  return result.success ? result.data : undefined;
}`,
      built('z.object'),
    ),
    reported(
      'a schema that uses another schema of the file',
      `import * as zod from 'zod';
const line = zod.object({ sku: zod.string() });
export function read(body: unknown) {
  return «zod.object({ lines: zod.array(line) }).parse(body);
}`,
      built('z.object'),
    ),
    reported(
      'a check that reads only its own value',
      `${ZOD}
export function read(body: unknown) {
  return «z.object({ name: z.string().refine((name) => name !== 'root') }).parse(body);
}`,
      built('z.object'),
    ),
  ],
});

tester.run('reusable-object-per-call: templates and parsers', rule, {
  valid: [
    silent(
      'the template is a parameter',
      `import Handlebars from 'handlebars';
export const render = (text: string, data: object) => Handlebars.compile(text)(data);`,
    ),
    silent(
      'the compiled template is kept',
      `import Handlebars from 'handlebars';
let page: HandlebarsTemplateDelegate | undefined;
export function render(data: object) {
  page ??= Handlebars.compile('<p>{{name}}</p>');
  return page(data);
}`,
    ),
    silent(
      'a parser that gets plugins of the caller',
      `import MarkdownIt from 'markdown-it';
export function parser(plugin: Plugin) {
  const markdown = new MarkdownIt({ html: true });
  markdown.use(plugin);
  return markdown;
}`,
    ),
  ],
  invalid: [
    reported(
      'a Handlebars template of the file',
      `import Handlebars from 'handlebars';
const PAGE = '<p>{{name}}</p>';
export const render = (data: object) => «Handlebars.compile(PAGE)(data);`,
      built('Handlebars.compile'),
    ),
    reported(
      'a lodash template',
      `import _ from 'lodash';
export const greet = (name: string) => «_.template('Hello <%= name %>')({ name });`,
      built('_.template'),
    ),
    reported(
      'an EJS template',
      `import ejs from 'ejs';
export function greet(name: string) {
  const render = «ejs.compile('Hello <%= name %>');
  return render({ name });
}`,
      built('ejs.compile'),
    ),
    reported(
      'a Markdown parser',
      `import MarkdownIt from 'markdown-it';
export const html = (text: string) => «new MarkdownIt({ linkify: true }).render(text);`,
      built('MarkdownIt'),
    ),
  ],
});
