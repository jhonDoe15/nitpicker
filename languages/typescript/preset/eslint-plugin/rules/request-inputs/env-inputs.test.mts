import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-uncoerced-request-input.mts';
import { expectedError } from './test-support/expected-error.mts';

const tester = typescriptRuleTester();
const ZOD = "import { z } from 'zod';\n";
const T3 = "import { createEnv } from '@t3-oss/env-nextjs';\n";
const FLAG = 'z.object({ DEBUG: z.coerce.boolean() })';

function flagged(code: string, field = 'DEBUG', source = 'environment') {
  return { code: `${ZOD}${code}`, errors: [expectedError('booleanCast', { field, source })] };
}

const CASTS_ONLY = [{ castsOnly: true }];
const QUERY_NUMBER =
  'export const list = (req) => z.object({ page: z.number() }).parse(req.query);';

tester.run('no-uncoerced-request-input on the environment and search params', rule, {
  valid: [
    { code: `${ZOD}${QUERY_NUMBER}`, options: CASTS_ONLY },
    `${ZOD}export const env = z.object({ PORT: z.number() }).parse(process.env);`,
    `${ZOD}export const load = (body) => ${FLAG}.parse(body);`,
    `${ZOD}export const load = (formData) => ${FLAG}.parse(Object.fromEntries(formData));`,
    `${ZOD}export const env = ${FLAG}.parse({ DEBUG: false });`,
    `${ZOD}export const env = ${FLAG}.parse({ ...process.env, DEBUG: true });`,
    `${ZOD}export const env = ${FLAG}.parse(process.env.DEBUG === 'true');`,
    `${ZOD}export const debug = z.coerce.boolean().parse(process.env.DEBUG === '1');`,
    `${ZOD}export const env = z.object({ DEBUG: z.stringbool() }).parse(process.env);`,
    `${ZOD}export const env = z.object({ DEBUG: z.coerce.boolean().catch(false) }).parse(process.env);`,
    `${ZOD}export const load = (config) => ${FLAG}.parse(config.env);`,
    `${ZOD}import { env } from './env';\nexport const load = () => ${FLAG}.parse(env);`,
    `${ZOD}export const load = (process) => ${FLAG}.parse(process.env);`,
    `${ZOD}const process = { env: { DEBUG: false } };\nexport const env = ${FLAG}.parse(process.env);`,
    `${ZOD}export const env = z.object({ DEV: z.coerce.boolean() }).parse(import.meta.env);`,
    `${ZOD}export const dev = z.coerce.boolean().parse(import.meta.env.DEV);`,
    `${ZOD}export const size = z.coerce.boolean().parse(process.env.FLAGS?.length);`,
    `${ZOD}const searchParams = { DEBUG: false };\nexport const env = ${FLAG}.parse(searchParams);`,
    `${ZOD}export const load = (state) => ${FLAG}.parse(state.searchParams);`,
    `${ZOD}const raw = process.env;\nexport const load = ({ raw }) => z.coerce.boolean().parse(raw.DEBUG);`,
    `${ZOD}const raw = process.env;\nexport const load = (items) => { for (const raw of items) z.coerce.boolean().parse(raw.DEBUG); };`,
    `${ZOD}export const env = ${FLAG}.parse({ PORT: process.env.PORT });`,
    `import { createEnv } from './env';\n${ZOD}export const env = createEnv({ server: { DEBUG: z.coerce.boolean() } });`,
    `${T3}${ZOD}export const env = createEnv({ server: { PORT: z.coerce.number() }, runtimeEnv: process.env });`,
  ],
  invalid: [
    { ...flagged(`export const env = ${FLAG}.parse(process.env);`), options: CASTS_ONLY },
    {
      ...flagged(`export const list = (req) => ${FLAG}.parse(req.query);`, 'DEBUG', 'query string'),
      options: CASTS_ONLY,
    },
    flagged(`export const env = ${FLAG}.parse(process.env);`),
    flagged(`export const env = ${FLAG}.safeParse(import.meta.env);`),
    flagged(`export const env = ${FLAG}.parse(Bun.env);`),
    flagged(`import { env } from 'node:process';\nexport const config = ${FLAG}.parse(env);`),
    flagged(`const raw = process.env;\nexport const env = ${FLAG}.parse(raw);`),
    flagged(`export const env = ${FLAG}.parse({ ...process.env });`),
    flagged(`export const env = ${FLAG}.parse({ DEBUG: process.env.DEBUG ?? 'false' });`),
    flagged(`const Env = ${FLAG};\nexport const env = Env.parse(process.env);`),
    flagged(`export const debug = z.coerce.boolean().parse(process.env.DEBUG);`),
    flagged(`export const debug = z.coerce.boolean().default(false).parse(process.env['DEBUG']);`),
    flagged(
      `export const load = (url) => ${FLAG}.parse(Object.fromEntries(url.searchParams));`,
      'DEBUG',
      'URL search parameters',
    ),
    flagged(
      `export const load = (searchParams) => z.coerce.boolean().parse(searchParams.get('all'));`,
      'all',
      'URL search parameters',
    ),
    {
      code: `${T3}${ZOD}export const env = createEnv({ server: { DEBUG: z.coerce.boolean() }, runtimeEnv: process.env });`,
      errors: [expectedError('booleanCast', { field: 'DEBUG', source: 'environment' })],
    },
  ],
});
