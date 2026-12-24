import { RuleTester, type Rule } from 'eslint';
import { afterAll, afterEach, beforeAll, beforeEach, describe, it } from 'vitest';
import { rule as untypedNoComments } from '../../../typescript/preset/eslint-plugin/rules/modules/no-comments.mts';
import { rule as untypedNoHandwrittenBoundaryGuard } from '../../../typescript/preset/eslint-plugin/rules/boundaries/no-handwritten-boundary-guard.mts';
import { rule as untypedNoUnknownInDomain } from '../../../typescript/preset/eslint-plugin/rules/boundaries/no-unknown-in-domain.mts';
import { rule as untypedReportModuleLoadEffects } from '../../../typescript/preset/eslint-plugin/rules/modules/report-module-load-effects.mts';

function isRuleModule(candidate: unknown): candidate is Rule.RuleModule {
  return typeof candidate === 'object' && candidate !== null && 'create' in candidate;
}

function ruleOf(candidate: unknown): Rule.RuleModule {
  if (!isRuleModule(candidate)) {
    throw new TypeError('The imported rule has no create function');
  }
  return candidate;
}

const noComments = ruleOf(untypedNoComments);
const noHandwrittenBoundaryGuard = ruleOf(untypedNoHandwrittenBoundaryGuard);
const noUnknownInDomain = ruleOf(untypedNoUnknownInDomain);
const reportModuleLoadEffects = ruleOf(untypedReportModuleLoadEffects);

Object.assign(RuleTester, {
  afterAll,
  afterEach,
  beforeAll,
  beforeEach,
  describe,
  it,
  itOnly: it.only,
});

const tester = new RuleTester({
  languageOptions: { ecmaVersion: 'latest', sourceType: 'module' },
});

const jsdocTypes = [{ jsdocTypes: true }];

tester.run('no-comments with JSDoc types', noComments, {
  valid: [
    {
      code: '/** @extends {Base<string>} */\nexport class Child extends Base {}',
      options: jsdocTypes,
    },
    {
      code: '/** @param {string} name */\nexport function greet(name) { return name; }',
      options: jsdocTypes,
    },
    {
      code: '/**\n * @param {string} name\n * @returns {string}\n */\nexport function greet(name) { return name; }',
      options: jsdocTypes,
    },
    { code: '/** @type {const} */\nconst names = ["a"];', options: jsdocTypes },
    { code: 'const names = /** @type {const} */ (["a"]);', options: jsdocTypes },
    { code: '/** @typedef {{ id: string }} Row */', options: jsdocTypes },
    {
      code: '/** @template T */\nexport function id(value) { return value; }',
      options: jsdocTypes,
    },
    { code: "/** @import {Row} from './row.js' */", options: jsdocTypes },
    { code: '// prettier-ignore\nconst value = 1;', options: jsdocTypes },
    { code: '/** @type {Row} */\nconst row = make();', options: jsdocTypes },
    { code: 'const value = 1;', options: jsdocTypes },
  ],
  invalid: [
    ...['/** istanbul ignore next */', '// c8 ignore next', '/* Stryker disable all */'].map(
      (comment) => ({
        code: `${comment}\nexport function add(a, b) { return a + b; }`,
        options: jsdocTypes,
        output: 'export function add(a, b) { return a + b; }',
        errors: [{ messageId: 'coverageSuppression' }],
      }),
    ),
    {
      code: '/** Adds two numbers. */\nexport function add(a, b) { return a + b; }',
      options: jsdocTypes,
      errors: [{ messageId: 'jsdocProse' }],
    },
    {
      code: '/** @param {number} a the first operand */\nexport function inc(a) { return a + 1; }',
      options: jsdocTypes,
      errors: [{ messageId: 'jsdocProse' }],
    },
    {
      code: '/** @enum {string} */\nexport const Mode = {};',
      options: jsdocTypes,
      errors: [
        {
          messageId: 'jsdocUnsupportedTag',
          data: { tag: 'enum' },
        },
      ],
    },
    {
      code: '/**\n * @constructor\n * @param {number} size\n */\nexport function Shape(size) {\n  this.size = size;\n}',
      options: jsdocTypes,
      errors: [{ messageId: 'jsdocUnsupportedTag', data: { tag: 'constructor' } }],
    },
    {
      code: '/** @param name */\nexport function greet(name) { return name; }',
      options: jsdocTypes,
      errors: [{ messageId: 'jsdocMalformed', data: { usage: '@param {Type} name' } }],
    },
    {
      code: '/** @param {any} value */\nexport function keep(value) { return value; }',
      options: jsdocTypes,
      errors: [{ messageId: 'jsdocAnyType' }],
    },
    {
      code: '/** @returns {string | null} */\nexport function find() { return undefined; }',
      options: jsdocTypes,
      errors: [{ messageId: 'jsdocNullType' }],
    },
    {
      code: '/** @returns {?string} */\nexport function find() { return undefined; }',
      options: jsdocTypes,
      errors: [{ messageId: 'jsdocNullType' }],
    },
    {
      code: 'const row = /** @type {Row} */ (value);',
      options: jsdocTypes,
      errors: [{ messageId: 'jsdocCast' }],
    },
    {
      code: '/** @type {Row} */ (value).id;',
      options: jsdocTypes,
      errors: [{ messageId: 'jsdocCast' }],
    },
    {
      code: '// a line comment\nconst value = 1;',
      options: jsdocTypes,
      output: 'const value = 1;',
      errors: [{ messageId: 'comment' }],
    },
    {
      code: '/* a block comment */\nconst value = 1;',
      options: jsdocTypes,
      output: 'const value = 1;',
      errors: [{ messageId: 'comment' }],
    },
    {
      code: '// @ts-ignore\nconst value = 1;',
      options: jsdocTypes,
      output: 'const value = 1;',
      errors: [{ messageId: 'typescriptSuppression' }],
    },
    {
      code: '/** @ts-expect-error */\nconst value = 1;',
      options: jsdocTypes,
      output: 'const value = 1;',
      errors: [{ messageId: 'typescriptSuppression' }],
    },
    {
      code: '// eslint-disable-next-line no-undef\nconst value = 1;',
      options: jsdocTypes,
      output: 'const value = 1;',
      errors: [{ messageId: 'eslintSuppression' }],
    },
    {
      code: '/** @param {string} name */\nfunction greet(name) { return name; }',
      output: 'function greet(name) { return name; }',
      errors: [{ messageId: 'internalDocComment' }],
    },
  ],
});

const jsdoc = [{ jsdoc: true }];

tester.run('no-unknown-in-domain with JSDoc types', noUnknownInDomain, {
  valid: [
    {
      code: '/** @param {string} value */\nexport function keep(value) { return value; }',
      options: jsdoc,
    },
    { code: '/** @returns {unknown} */\nexport function read() { return 1; }', options: jsdoc },
    {
      code: '/** @param {unknown} cause */\nexport function wrap(cause) { return cause; }',
      options: jsdoc,
    },
    { code: '/** @param {unknown} value */\nexport function keep(value) { return value; }' },
    {
      code: '/** @param {unknown} value */\nexport function keep(value) { return value; }',
      options: [{ jsdoc: false }],
    },
  ],
  invalid: [
    {
      code: '/** @param {unknown} value */\nexport function keep(value) { return value; }',
      options: jsdoc,
      errors: [{ messageId: 'unknownType' }],
    },
    {
      code: '/** @typedef {{ payload: unknown }} Message */',
      options: jsdoc,
      errors: [{ messageId: 'unknownType' }],
    },
    {
      code: '/** @returns {{ readonly payload: unknown }} */\nexport function read() { return { payload: 1 }; }',
      options: jsdoc,
      errors: [{ messageId: 'unknownType' }],
    },
    {
      code: '/** @typedef {Readonly<{ readonly payload: unknown }>} Wrapped */',
      options: jsdoc,
      errors: [{ messageId: 'unknownType' }],
    },
    {
      code: '/**\n * @param {string} id\n * @param {Record<string, unknown>} bag\n */\nexport function keep(id, bag) { return [id, bag]; }',
      options: jsdoc,
      errors: [{ messageId: 'unknownType' }],
    },
  ],
});

tester.run('no-handwritten-boundary-guard with JSDoc types', noHandwrittenBoundaryGuard, {
  valid: [
    { code: '/** @returns {boolean} */\nexport function ok() { return true; }', options: jsdoc },
    {
      code: '/** @returns {value is string} */\nexport function isText(value) { return typeof value === "string"; }',
    },
    {
      code: '/** @returns {value is string} */\nexport function isText(value) { return typeof value === "string"; }',
      options: [{ jsdoc: false }],
    },
    { code: 'schema.parse(JSON.parse(text));', options: jsdoc },
  ],
  invalid: [
    {
      code: '/** @returns {value is string} */\nexport function isText(value) { return typeof value === "string"; }',
      options: jsdoc,
      errors: [{ messageId: 'typePredicate' }],
    },
    {
      code: '/** @return {asserts value is Row} */\nexport function assertRow(value) { return value; }',
      options: jsdoc,
      errors: [{ messageId: 'typePredicate' }],
    },
    {
      code: 'const value = JSON.parse(text);',
      options: jsdoc,
      errors: [{ messageId: 'unparsedJson' }],
    },
  ],
});

const commonJs = [{ commonJsExports: true }];

tester.run('report-module-load-effects with CommonJS exports', reportModuleLoadEffects, {
  valid: [
    { code: 'module.exports = { pad };', options: commonJs },
    { code: 'module.exports.pad = pad;', options: commonJs },
    { code: 'exports.pad = pad;', options: commonJs },
    { code: 'exports.nested.pad = pad;', options: commonJs },
    { code: 'module.exports = { pad };' },
    { code: 'module.exports = { pad };', options: [{ commonJsExports: false }] },
    { code: 'exports.pad = pad;' },
  ],
  invalid: [
    { code: 'module.exports = { pad: load() };', errors: [{ messageId: 'topLevelExpression' }] },
    {
      code: 'module.exports = load();',
      options: [{ commonJsExports: false }],
      errors: [{ messageId: 'topLevelExpression' }],
    },
    { code: 'exports.pad = load();', errors: [{ messageId: 'topLevelExpression' }] },
    { code: 'module.exports();', options: commonJs, errors: [{ messageId: 'topLevelExpression' }] },
    {
      code: 'module.exports += pad;',
      options: commonJs,
      errors: [{ messageId: 'topLevelExpression' }],
    },
    {
      code: 'module.other = pad;',
      options: commonJs,
      errors: [{ messageId: 'topLevelExpression' }],
    },
    { code: 'exports = pad;', options: commonJs, errors: [{ messageId: 'topLevelExpression' }] },
    {
      code: 'registry.exports = pad;',
      options: commonJs,
      errors: [{ messageId: 'topLevelExpression' }],
    },
    { code: 'initialize();', options: commonJs, errors: [{ messageId: 'topLevelExpression' }] },
    { code: 'value = 1;', options: commonJs, errors: [{ messageId: 'topLevelExpression' }] },
  ],
});
