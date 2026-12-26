import { Linter } from 'eslint';
import { describe, expect, it } from 'vitest';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { askedRule } from '../../test-support/engine-cases/asked/asked-rule.mts';

const rule = askedRule('naming-convention');

const OPTIONS = [
  { selector: 'variable', format: ['camelCase', 'UPPER_CASE'] },
  { selector: 'parameter', format: ['camelCase'] },
];

function pick(value: unknown, key: string): unknown {
  return typeof value === 'object' && value !== null ? Reflect.get(value, key) : undefined;
}

function lintWithoutParserServices(code: string) {
  const linter = new Linter({ configType: 'flat' });
  return linter
    .verify(code, [
      {
        plugins: { nitpicker: { rules: { 'naming-convention': rule } } },
        languageOptions: { ecmaVersion: 'latest', sourceType: 'module' },
        rules: { 'nitpicker/naming-convention': ['error', ...OPTIONS] },
      },
    ])
    .map(({ ruleId, message }) => `${String(ruleId)}: ${message}`);
}

describe('nitpicker/naming-convention without type information', () => {
  it('is not routed to the type-aware lint', () => {
    const wrapped: unknown = rule;

    expect(pick(pick(pick(wrapped, 'meta'), 'docs'), 'requiresTypeChecking')).toBe(false);
  });

  it('checks names when the parser gives no TypeScript services', () => {
    expect(
      lintWithoutParserServices(
        "import { z } from 'zod';\nexport const total_count = 1;\nexport const Order = z.object({});\n",
      ),
    ).toEqual([
      'nitpicker/naming-convention: Variable name `total_count` must match one of the following formats: camelCase, UPPER_CASE',
    ]);
  });
});

typescriptRuleTester().run('naming-convention next to import-equals', {
  valid: [
    {
      code: "import fs = require('node:fs'); export const total = fs;",
      options: OPTIONS,
    },
  ],
  invalid: [
    {
      code: "import z = require('zod'); export const Order = z.object({});",
      options: OPTIONS,
      errors: [{ messageId: 'doesNotMatchFormat' }],
    },
  ],
});

const ZOD = "import { z } from 'zod';";
const IMPORTED_BASE = "import { Base } from './base';";

function chainOfSchemas(length: number): string {
  const links = Array.from({ length }, (_, index) =>
    index === 0
      ? 'const part0 = z.object({});'
      : `const part${String(index)} = part${String(index - 1)}.extend({});`,
  );
  return `${ZOD} ${links.join(' ')} export const Order = part${String(length - 1)}.extend({});`;
}

function withOptions(codes: readonly string[]) {
  return codes.map((code) => ({ code, options: OPTIONS }));
}

function pascalCase(codes: readonly string[], count = 1) {
  return codes.map((code) => ({
    code,
    options: OPTIONS,
    errors: Array.from({ length: count }, () => ({ messageId: 'doesNotMatchFormat' })),
  }));
}

typescriptRuleTester().run('naming-convention for schemas and components', {
  valid: withOptions([
    `${ZOD} export const Order = z.object({});`,
    `${ZOD} const part = z.object({}); export const Order = part.extend({}) satisfies unknown;`,
    `${IMPORTED_BASE} export const Order = Base.extend({});`,
    'export function render(Slot: ComponentType) {}',
    'export function render(Slot: React.FC) {}',
    'export function render(ItemComponent) {}',
  ]),
  invalid: [
    ...pascalCase([
      `${IMPORTED_BASE} export const Order = Base.custom({});`,
      `${IMPORTED_BASE} export const Order = Base;`,
      `${IMPORTED_BASE} export const Order = Base['extend']({});`,
      'export const Order = Missing.extend({});',
      'export const Order = 5;',
      'export let Order;',
      `${ZOD} let part = z.object({}); export const Order = part.extend({});`,
      chainOfSchemas(6),
      'export function render(Slot: string) {}',
      'export function render(Slot: Missing) {}',
      'export function render(Slot) {}',
      'export function render({ Slot }) {}',
    ]),
    ...pascalCase(['const Left = Right.extend({}); const Right = Left.extend({});'], 2),
  ],
});
