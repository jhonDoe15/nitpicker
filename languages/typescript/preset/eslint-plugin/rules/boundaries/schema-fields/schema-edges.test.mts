import tseslint from 'typescript-eslint';
import { cases, configuredRuleTester, reported } from '../../../test-support/rule-tester.mts';
import { rule } from '../no-unvalidated-schema-field.mts';

const tester = configuredRuleTester({
  languageOptions: { ecmaVersion: 'latest', sourceType: 'module', parser: tseslint.parser },
});

const ZOD = "import { z } from 'zod';";
const JOI = "import Joi from 'joi';";
const AJV = "import Ajv from 'ajv'; const ajv = new Ajv();";
const TYPIA = "import typia from 'typia';";
const SCHEMA = "import { Schema } from 'effect';";

tester.run('no-unvalidated-schema-field schema shapes that hold no unchecked value', rule, {
  valid: cases([
    `${ZOD} const a = b; const b = a; z.object({ x: a });`,
    `${ZOD} z.object({ x: base['optional']() });`,
    `${ZOD} z.object({ x: z.string() }).catchall();`,
    `${ZOD} z.object({ x: z[kind] });`,
    `${ZOD} z.object({ x: makeSchema()() });`,
    'const z = buildMocks(); z.object({ x: z.unknown() });',
    'class Holder { #make; run() { return this.#make({ x: 1 }); } }',
    'handlers[kind]();',
    `${SCHEMA} Schema.Struct({ x: Schema.Record(shape) });`,
    `${SCHEMA} Schema.Struct({ x: Schema.Record({ key: Schema.String }) });`,
    `${JOI} Joi.object({ x: Joi.string() }).options();`,
  ]),
  invalid: [
    ...reported('unvalidatedField', [
      "import * as lib from 'zod'; lib.z.object({ x: lib.z.unknown() });",
      `${SCHEMA} Schema.Struct({ x: Schema.Record({ key: Schema.String, value: Schema.Unknown }) });`,
    ]),
    ...reported('looseObject', [
      `${JOI} Joi.object({ x: Joi.string() }).options({ 'allowUnknown': true });`,
    ]),
    ...reported('customWithoutValidator', [`${ZOD} z.object({ x: z.custom() });`]),
  ],
});

tester.run('no-unvalidated-schema-field ajv schema sources', rule, {
  valid: cases([
    `${AJV} registry.lookup().compile({ type: 'object', properties: { a: {} } });`,
    `${AJV} ajv.compile();`,
    `${AJV} ajv.compile(buildSchema());`,
    `${AJV} ajv.compile({ type: 'object', properties: shared, patternProperties: patterns });`,
  ]),
  invalid: [
    ...reported('looseObject', [
      `${AJV} ajv.compile({ type: 'object', 'additionalProperties': true });`,
    ]),
    {
      code: `${AJV} ajv.compile({ type: 'object', patternProperties: { '^x': {} } });`,
      errors: [
        {
          messageId: 'looseObject',
          data: {
            form: 'A patternProperties entry of {} or true',
            allowed:
              'additionalProperties: false, which rejects unknown keys (removeAdditional on the Ajv instance drops them instead)',
          },
        },
      ],
    },
  ],
});

tester.run('no-unvalidated-schema-field typed declarations', rule, {
  valid: cases([
    "import { IsOptional } from 'class-validator'; class Dto { @(this.pick()) @IsOptional() name?: string; }",
    `${TYPIA} typia.assert<{ tags: Array }>(input);`,
    `${TYPIA} typia.assert<${'{ a: '.repeat(8)}unknown${' }'.repeat(8)}>(input);`,
    "import * as t from 'typia'; t<{ meta: unknown }>(input);",
  ]),
  invalid: [
    ...reported('unvalidatedField', [
      "import { Allow } from 'class-validator'; class Dto { @Allow payload: unknown; }",
      `${TYPIA} export interface User { meta: unknown } typia.createIs<User>();`,
      `${TYPIA} typia.assert<{ run(): void; meta: unknown }>(input);`,
    ]),
  ],
});
