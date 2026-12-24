import { configuredRuleTester, typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-uncoerced-request-input.mts';
import { expectedError } from './test-support/expected-error.mts';

const tester = typescriptRuleTester();
const ZOD = "import { z } from 'zod';\n";
const VALIBOT = "import * as v from 'valibot';\n";
const HONO = "import { zValidator } from '@hono/zod-validator';\n";

type ExpectedError = [string, Record<string, string>?];

function invalid(code: string, errors: ExpectedError[], filename?: string) {
  return {
    code,
    ...(filename === undefined ? {} : { filename }),
    errors: errors.map(([messageId, data]) => expectedError(messageId, data)),
  };
}

tester.run('no-uncoerced-request-input on request schemas', rule, {
  valid: [
    `${ZOD}const Query = z.object({ page: z.number() });\nexport function list(req, Query) { return Query.parse(req.query); }`,
    `${ZOD}const Query = z.object({ page: z.number() });\nexport function list(req) { const Query = z.object({ page: z.coerce.number() }); return Query.parse(req.query); }`,
    `${ZOD}const key = 'page';\nexport const list = (req) => z.object({ [key]: z.number() }).parse(req.query);`,
    `${ZOD}const Query = z.object({ page: z.number().or(z.string().transform(Number)), size: z.number().catch(20) });\nexport const list = (req) => Query.parse(req.query);`,
    `${ZOD}const Query = z.object({ page: z.number(), name: z.string() });\nexport const list = (req) => Query.omit({ page: true } as const).parse(req.query);`,
    `${ZOD}const Query = z.object({ limit: z.coerce.number() });\nexport function list(req) { return Query.parse(req.query); }`,
    `${ZOD}const Body = z.object({ limit: z.number() });\nexport function create(req) { return Body.parse(req.body); }`,
    `${ZOD}const Query = z.object({ limit: z.number() });\nexport function load(input) { return Query.parse(input.query); }`,
    `${ZOD}export function list(req) { return z.object({ id: z.string().uuid(), at: z.preprocess((value) => new Date(String(value)), z.date()) }).parse(req.params); }`,
    `${ZOD}const Query = z.object({ limit: z.union([z.number(), z.string()]) });\nexport function list(req) { return Query.parse(req.query); }`,
    `${VALIBOT}const Query = v.object({ limit: v.pipe(v.string(), v.toNumber(), v.number()) });\nexport function list(req) { return v.parse(Query, req.query); }`,
    `${HONO}${ZOD}export const route = zValidator('json', z.object({ limit: z.number() }));`,
    `${ZOD}export const route = { schema: { body: z.object({ limit: z.number() }) } };`,
    `export const route = { schema: { querystring: { type: 'object', properties: { limit: { type: 'integer' } } } } };`,
    `${ZOD}export function show(c) { return z.object({ page: z.number() }).parse(c.req.toString()); }`,
    `${ZOD}export function show(req) { return z.object({ page: z.number() }).parse(req.constructor); }`,
    `${ZOD}export const route = { schema: { toString: z.object({ page: z.number() }) } };`,
    `import { parse } from './schemas';\nexport function list(req) { return parse(req.query); }`,
  ],
  invalid: [
    invalid(
      `${ZOD}const Query = z.object({ limit: z.number().int().min(1).default(20), name: z.string() });\nexport function list(req) { return Query.parse(req.query); }`,
      [['rejected', { field: 'limit', source: 'query string', form: 'z.number()' }]],
    ),
    invalid(
      `${ZOD}const Limit = z.number();\nconst Query = z.object({ limit: Limit, all: z.boolean().optional() });\nexport async function list(request) { return Query.safeParseAsync(request.query); }`,
      [
        ['rejected', { field: 'limit' }],
        [
          'rejected',
          {
            field: 'all',
            fix: "z.stringbool() (zod 4) or z.enum(['true', 'false']).transform((value) => value === 'true')",
          },
        ],
      ],
    ),
    invalid(
      `${ZOD}export function get(req) { return z.object({ id: z.bigint() }).parse(req.params); }`,
      [['rejected', { field: 'id', source: 'path', fix: 'z.coerce.bigint()' }]],
    ),
    invalid(
      `${ZOD}const Headers = z.object({ retry: z.object({ count: z.int32() }) });\nexport function get(ctx) { return Headers.parse(ctx.request.headers); }`,
      [['rejected', { field: 'retry.count', source: 'headers' }]],
    ),
    invalid(
      `${VALIBOT}const Query = v.object({ limit: v.optional(v.pipe(v.number(), v.integer())), all: v.boolean() });\nexport function list(req) { return v.parse(Query, req.query); }`,
      [
        [
          'rejected',
          {
            field: 'limit',
            form: 'v.number()',
            fix: 'v.pipe(v.string(), v.toNumber(), v.number())',
          },
        ],
        ['rejected', { field: 'all' }],
      ],
    ),
    invalid(
      `${HONO}${ZOD}export const route = zValidator('query', z.object({ page: z.number(), all: z.coerce.boolean() }));`,
      [
        ['rejected', { field: 'page' }],
        ['booleanCast', { field: 'all', form: 'z.coerce.boolean()' }],
      ],
    ),
    invalid(
      `${HONO}${ZOD}export const route = zValidator('form', z.object({ size: z.number() }));`,
      [['rejected', { field: 'size', source: 'multipart form' }]],
    ),
    invalid(
      `${ZOD}const Base = z.object({ page: z.number(), size: z.number() });\nconst Extra = z.object({ size: z.coerce.number(), all: z.boolean() });\nexport const list = (req) => Base.merge(Extra).parse(req.query);`,
      [
        ['rejected', { field: 'page' }],
        ['rejected', { field: 'all' }],
      ],
    ),
    invalid(
      `${ZOD}const Base = z.object({ page: z.number() });\nconst Extra = z.object({ page: z.coerce.number(), size: z.int() });\nexport const list = (req) => Base.extend(Extra.shape).pick({ size: true }).parse(req.query);`,
      [['rejected', { field: 'size' }]],
    ),
    invalid(
      `${ZOD}export function list(c) { return z.object({ page: z.number() }).parse(c.req.query()); }`,
      [['rejected', { field: 'page' }]],
    ),
    invalid(
      `${ZOD}const Query = z.object({ page: z.number() });\nexport const route = { schema: { querystring: Query, params: z.object({ id: z.number() }) } };`,
      [
        ['rejected', { field: 'page', source: 'query string' }],
        ['rejected', { field: 'id', source: 'path' }],
      ],
    ),
    invalid(
      "const { z } = require('zod');\nconst Query = z.object({ page: z.number() });\nexports.list = (req) => Query.parse(req.query);",
      [['rejected', { field: 'page' }]],
      'routes.js',
    ),
  ],
});

configuredRuleTester({ languageOptions: { ecmaVersion: 'latest', sourceType: 'module' } }).run(
  'no-uncoerced-request-input without the TypeScript parser',
  rule,
  {
    valid: ['page.js', 'page.mjs', 'page.ts'].map((filename) => ({
      filename,
      code: 'export const limit = 20;',
    })),
    invalid: [],
  },
);
