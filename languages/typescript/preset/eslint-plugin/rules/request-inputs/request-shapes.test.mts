import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-uncoerced-request-input.mts';
import { expectedError } from './test-support/expected-error.mts';

const tester = typescriptRuleTester();
const ZOD = "import { z } from 'zod';\n";

type ExpectedError = [string, Record<string, string>?];

function rejected(code: string, fields: string[], filename?: string) {
  const errors = fields.map((field): ExpectedError => ['rejected', { field }]);
  return {
    code,
    ...(filename === undefined ? {} : { filename }),
    errors: errors.map(([messageId, data]) => expectedError(messageId, data)),
  };
}

function parsed(shape: string, setup = '') {
  return `${ZOD}${setup}export const list = (req) => z.object(${shape}).parse(req.query);`;
}

function queried(schema: string, setup = '') {
  return `${ZOD}${setup}export const list = (req) => ${schema}.parse(req.query);`;
}

tester.run('no-uncoerced-request-input on unusual schema shapes', rule, {
  valid: [
    parsed("{ page: z.literal('a') }"),
    parsed('{ page: z.literal() }'),
    parsed('{ page: Schemas.page }'),
    parsed('{ page: makeSchema() }'),
    parsed('{ page: this.limit() }'),
    parsed('{ page: z[kind]() }'),
    parsed('{ page: B }', 'const A = B.optional();\nconst B = A.optional();\n'),
    queried('Query', 'const Query = Query.extend({});\n'),
    queried(
      'Base.extend(makeShape()).pick({ page: true })',
      'const Base = z.object({ page: z.number() });\n',
    ),
    queried('z.string().pick({ page: true })'),
    `import zod from 'zod';\nexport const list = (req) => zod.object({ page: zod(zod.number()) }).parse(req.query);`,
    'const { z } = require(library);\nexport const list = (req) => z.object({ page: z.number() }).parse(req.query);',
    "const [z] = require('zod');\nexport const list = (req) => z.object({ page: z.number() }).parse(req.query);",
    `${ZOD}export const list = (req) => handlers['page'](req.query);`,
    `${ZOD}export const list = (req) => z.object({ page: z.number() }).parse();`,
    `import { zValidator } from './validator';\n${ZOD}export const route = zValidator('query', z.object({ page: z.number() }));`,
    `${ZOD}export const route = { schema: Schema };`,
    `${ZOD}export const route = { schema: { [part]: z.object({ page: z.number() }) } };`,
  ],
  invalid: [
    rejected(
      "import * as path from 'node:path';\nimport { z } from 'zod';\nexport const list = (req) => z.object({ page: z.number() }).parse(req.query);",
      ['page'],
    ),
    rejected(
      queried(
        'Query',
        'const Query = z.object({ page: z.number() });\nconst first = (req) => Query.parse(req.query);\n',
      ),
      ['page'],
    ),
    rejected(
      parsed(
        '{ one: z.literal(1), big: z.literal(2n), on: z.literal(true), off: z.literal(false) }',
      ),
      ['one', 'big', 'on', 'off'],
    ),
    rejected(parsed('{ page }', 'const page = z.number();\n'), ['page']),
    rejected(parsed('{ get self() { return 1; }, page: z.number() }'), ['page']),
    rejected(
      queried(
        'Base.pick(["page"])',
        'const Base = z.object({ page: z.number(), size: z.number() });\n',
      ),
      ['page'],
    ),
    rejected(queried('Base.omit(buildKeys())', 'const Base = z.object({ page: z.number() });\n'), [
      'page',
    ]),
    rejected(
      "import z from 'zod';\nexport const list = (req) => z.object({ page: z.number() }).parse(req.query);",
      ['page'],
    ),
    rejected(
      "import { number, object } from 'zod';\nexport const list = (req) => object({ page: number() }).parse(req.query);",
      ['page'],
    ),
    rejected(
      "const fs = require('node:fs'), z = require('zod').z;\nconst { z: zod } = require('zod');\nexports.list = (req) => zod.object({ page: zod.number() }).parse(req.query);",
      ['page'],
      'routes.js',
    ),
    rejected(
      "const z = require('zod');\nexports.list = (req) => z.object({ page: z.number() }).parse(req.query);",
      ['page'],
      'routes.js',
    ),
    rejected(
      queried('z.object({ page: z.number() })', '').replace('req.query', '(req.query as unknown)!'),
      ['page'],
    ),
    rejected(
      `${ZOD}export const route = { schema: { ...base, querystring: z.object({ page: z.number() }) } };`,
      ['page'],
    ),
  ],
});
