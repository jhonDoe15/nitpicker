import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from '../reusable-object-per-call.mts';

const tester = typescriptRuleTester();
const ZOD = "import { z } from 'zod';";
const SCHEMA = 'z.object({ id: z.string() })';
const PARSE = `${SCHEMA}.parse(body)`;
const at = (code: string) => ({ code, filename: '/repo/src/main/order.tsx' });
const flagged = (code: string) => ({ ...at(code), errors: 1 });
const component = (declaration: string) => `${ZOD}\n${declaration}`;
const RENDER = `(body: unknown) => <b>{${PARSE}.id}</b>`;
const MARKDOWN = "import MarkdownIt from 'markdown-it';";
const parser = (body: string) => `${MARKDOWN}\nexport function html(text: string) { ${body} }`;

tester.run('reusable-object-per-call: components, hooks and wrappers', rule, {
  valid: [
    at(component(`export const order = wrap(${RENDER});`)),
    at(component(`export const Order = wrap(${RENDER});`)),
    at(component(`export const Order = React.memo(${RENDER});`)),
    at(component(`export default memo(${RENDER});`)),
    at(component(`export default function (body: unknown) { return <b>{${PARSE}.id}</b>; }`)),
    at(component(`export function useOrder(body: unknown) { return ${PARSE}; }`)),
  ],
  invalid: [
    flagged(component(`export const Order = memo(${RENDER});`)),
    flagged(component(`export function useOrder(body: unknown) { useLog(); return ${PARSE}; }`)),
    flagged(component(`export const Order = (body: unknown) => <>{${PARSE}.id}</>;`)),
  ],
});

tester.run('reusable-object-per-call: how a schema or a parser is used', rule, {
  valid: [
    `${ZOD}\nexport const read = (all: unknown[]) => all.map((body) => z[kind]({ a: 1 }).parse(body));`,
    `${ZOD}\nexport const read = (all: unknown[]) => all.map((body) => ${SCHEMA}[method](body));`,
    `${ZOD}\nexport const read = (all: unknown[]) => all.map((body) => ${SCHEMA}.parse);`,
    parser('const md = new MarkdownIt(); send(md); return md.render(text);'),
    parser('const md = new MarkdownIt(); md.use(text); return md.render(text);'),
    parser('const md = new MarkdownIt(); md.core(); return md.render(text);'),
    parser('return new MarkdownIt().use(text).render(text);'),
    parser('return new MarkdownIt().core;'),
    parser('let md = new MarkdownIt(); return md.render(text);'),
    parser('const [md] = new MarkdownIt(); return md;'),
    parser('const md = new MarkdownIt(); return text;'),
    parser('return new Parser().render(text);'),
    parser('return tools[pick]().render(text);'),
    parser('return make()().render(text);'),
  ],
  invalid: [
    {
      code: parser('const md = new MarkdownIt(); md.enable("table"); return md.render(text);'),
      errors: 1,
    },
    { code: parser('return new MarkdownIt().enable("table").render(text);'), errors: 1 },
    {
      code: "import * as _ from 'lodash';\nexport const show = (data: object) => _.template('a')(data);",
      errors: 1,
    },
    {
      code: "import { template } from 'lodash-es';\nexport const show = (data: object) => template('a')(data);",
      errors: 1,
    },
    {
      code: "import { compile } from 'ejs';\nexport const show = (data: object) => compile('a')(data);",
      errors: 1,
    },
    {
      code: "const ejs = require('ejs');\nexport const show = (data: object) => ejs.compile('a')(data);",
      errors: 1,
    },
  ],
});

tester.run('reusable-object-per-call: parts of a schema', rule, {
  valid: [
    `${ZOD}\nexport const read = (all: unknown[]) => all.map((b) => z.object({ a: make().x() }).parse(b));`,
    `${ZOD}\nlet base = z.string();\nexport const read = (all: unknown[]) => all.map((b) => z.object({ a: base.min(1) }).parse(b));`,
    `${ZOD}\nexport const read = (all: unknown[]) => all.map((b) => z.object({ a: (0 || z).string() }).parse(b));`,
    `${ZOD}\nimport { base } from './base';\nexport const read = (all: unknown[]) => all.map((b) => z.object({ a: base.min(1) }).parse(b));`,
    `${ZOD}\nconst a = b.min(1);\nconst b = a.min(1);\nexport const read = (all: unknown[]) => all.map((v) => z.object({ a: a.min(2) }).parse(v));`,
    `${ZOD}\nexport const read = (all: unknown[]) => all.map((b) => z.object({ a: z.literal(window) }).parse(b));`,
    `${ZOD}\nexport const read = (all: unknown[]) => all.map((b) => z.object({ a: z.custom(function () { return this.ok; }) }).parse(b));`,
  ],
  invalid: [
    {
      code: `${ZOD}
const name = z.string();
function check() { return true; }
class Id {}
enum Kind { A }
export const read = (all: unknown[]) =>
  all.map((b) =>
    z
      .object({
        a: name.min(1),
        b: z.custom(check),
        c: z.instanceof(Id),
        d: z.nativeEnum(Kind),
        e: z.instanceof(File),
      })
      .parse(b as Body),
  );`,
      errors: 1,
    },
  ],
});

tester.run('reusable-object-per-call: a type assertion inside a schema', rule, {
  valid: [],
  invalid: [
    {
      code: `${ZOD}
export const read = (all: unknown[]) => all.map((b) => z.object({ a: z.literal('x' as const) }).parse(b));`,
      errors: 1,
    },
  ],
});
