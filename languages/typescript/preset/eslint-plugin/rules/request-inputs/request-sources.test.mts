import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-uncoerced-request-input.mts';
import { expectedError } from './test-support/expected-error.mts';

const tester = typescriptRuleTester();
const ZOD = "import { z } from 'zod';\n";
const T3 = "import { createEnv } from '@t3-oss/env-core';\n";
const FLAG = 'z.object({ DEBUG: z.coerce.boolean() })';
const SEARCH = 'URL search parameters';

function cast(code: string, source = 'environment', field = 'DEBUG') {
  return { code: `${ZOD}${code}`, errors: [expectedError('booleanCast', { field, source })] };
}

function loaded(input: string, setup = '') {
  return `${ZOD}${setup}export const load = (url) => ${FLAG}.parse(${input});`;
}

tester.run('no-uncoerced-request-input on indirect text sources', rule, {
  valid: [
    loaded('config[key].DEBUG'),
    loaded('readFlags()'),
    loaded('url.searchParams.toString()'),
    loaded('new Map()'),
    loaded('{ [key]: process.env.DEBUG }'),
    loaded('{ DEBUG() { return true; } }'),
    `${ZOD}export const flag = z.stringbool().parse(process.env[name]);`,
    `${ZOD}export const load = (searchParams) => z.stringbool().parse(searchParams.get(key));`,
    `${ZOD}export const flag = z.coerce.boolean().parse(process.env);`,
    `${ZOD}const raw = process.env;\nexport const load = ([, raw]) => z.coerce.boolean().parse(raw.DEBUG);`,
    `${ZOD}const raw = process.env;\ntry { run(); } catch (raw) { z.coerce.boolean().parse(raw.DEBUG); }`,
    `${ZOD}const raw = process.env;\nswitch (mode) { case 1: const raw = {}; z.coerce.boolean().parse(raw.DEBUG); }`,
    `${T3}${ZOD}export const env = createEnv({ server: serverSchema });`,
    `${T3}${ZOD}export const env = createEnv(options);`,
  ],
  invalid: [
    cast(`import process from 'process';\nexport const env = ${FLAG}.parse(process.env);`),
    cast(`export const env = ${FLAG}.parse(((process.env)));`),
    cast(`export const env = ${FLAG}.parse(process.env!);`),
    cast(`export const env = ${FLAG}.parse(process.env as Record<string, string>);`),
    cast(`export const env = ${FLAG}.parse(process.env satisfies object);`),
    cast(`export const env = ${FLAG}.parse(process.env || {});`),
    cast(`const DEBUG = process.env.DEBUG;\nexport const env = ${FLAG}.parse({ DEBUG });`),
    cast(
      `export const load = (url) => ${FLAG}.parse(Object.fromEntries(url.searchParams.entries()));`,
      SEARCH,
    ),
    cast(
      `export const load = () => ${FLAG}.parse(Object.fromEntries(new URLSearchParams(text)));`,
      SEARCH,
    ),
    cast(`const raw = process.env;\ntry { run(); } catch { z.coerce.boolean().parse(raw.DEBUG); }`),
    cast(
      `const raw = process.env;\nswitch (mode) { case 1: z.coerce.boolean().parse(raw.DEBUG); }`,
    ),
    cast(
      `${T3}export const env = createEnv({ server: { ...shared, DEBUG: z.coerce.boolean() } });`,
    ),
  ],
});
