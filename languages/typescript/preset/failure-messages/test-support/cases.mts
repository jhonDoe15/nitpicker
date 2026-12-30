import * as typescriptParser from '@typescript-eslint/parser';
import { nitpickerRules } from '../../eslint-plugin/index.mts';
import loggingConfig from '../../eslint-config/policies/logging.config.mts';
import type { FailureMessageCase } from './typed/case-types.mts';
import { domainFailureMessageCases } from './domain-cases.mts';
import {
  strictDomainPolicy,
  strictPresetConfig,
  strictSyntaxPolicy,
} from '../../eslint-config/test-support/strict-scopes.mts';
import { adapterFailureMessageCases, adapterSyntaxFailureMessageCases } from './adapter-cases.mts';
import { productionPolicyConfig } from '../../eslint-config/policies/base.mts';
import { i18nFailureMessageCases } from '../../eslint-config/i18n/test-support/i18n-cases.mts';
import { reactFailureMessageCases } from './react-cases.mts';
import { testFailureMessageCases } from './test-cases.mts';
import { signatureFailureMessageCases } from './signatures/signature-cases.mts';
import { testHonestyFailureMessageCases } from './honesty/test-honesty-cases.mts';
import { withPolicies } from './typed/case-policies.mts';
import { FIXTURE_ROOT } from './project/fixture-root.mts';

const UNDEFINED_HINT = '`undefined`';
const FIX_TYPE_HINT = 'fix the type error';
const FOR_OF = 'for...of';

const strictCompositionRootConfig = productionPolicyConfig({
  'nitpicker/no-branch-in-composition-root': 'error',
  'nitpicker/no-managed-resource-construction-outside-composition-roots': 'error',
  'nitpicker/no-module-level-let': 'error',
});

const cognitiveComplexityConfig = [
  {
    files: ['**/*.ts'],
    languageOptions: { parser: typescriptParser },
    plugins: { nitpicker: nitpickerRules },
    rules: { 'nitpicker/cognitive-complexity': ['error', 0] },
  },
];

function strictCase([
  name = '',
  banned = '',
  allowed = '',
  filename = 'src/fixture.ts',
]: string[]): FailureMessageCase {
  return { name, config: strictSyntaxPolicy, filename, banned, allowed };
}

const typedFixture = 'src/fixture.ts';

async function typedStrictPolicy() {
  const project = { project: 'tsconfig.json', tsconfigRootDir: FIXTURE_ROOT };
  const parserOptions = { ...project, disallowAutomaticSingleRunInference: true };
  return strictPresetConfig({ parserOptions });
}

const failureMessageCases: FailureMessageCase[] = [
  {
    name: 'console call names the application logger',
    config: loggingConfig,
    filename: 'src/service.ts',
    banned: 'console.log("started");',
    allowed: 'application logger',
  },
  {
    name: 'standard stream names the write port',
    config: loggingConfig,
    filename: 'src/service.ts',
    banned: 'export const out = process.stdout;',
    allowed: 'write(text: string)',
  },
  ...[
    ['as assertion names narrowing', 'const value = input as string;', 'narrow'],
    ['angle-bracket assertion names narrowing', 'const value = <string>input;', 'narrow'],
    ['any names unknown', 'export function read(input: any) { return input; }', '`unknown`'],
    ['non-null assertion names the undefined check', 'const value = map.get(key)!;', 'undefined'],
    ['null literal names undefined', 'const value = null;', UNDEFINED_HINT],
    ['null return names undefined', 'function find() { return null; }', UNDEFINED_HINT],
    ['null type names undefined', 'type Maybe = string | null;', UNDEFINED_HINT],
    [
      'ts-ignore names fixing the type error',
      '// @ts-ignore\nconst value: number = "a";',
      FIX_TYPE_HINT,
    ],
    [
      'ts-expect-error names fixing the type error',
      '// @ts-expect-error\nconst value: number = "a";',
      FIX_TYPE_HINT,
    ],
    ['ts-nocheck names fixing the type error', '// @ts-nocheck\nconst value = 1;', FIX_TYPE_HINT],
    [
      'line comment names descriptive code',
      '// increments the counter\nconst value = 1;',
      'descriptive identifier',
    ],
    [
      'block comment names descriptive code',
      '/* explains */\nconst value = 1;',
      'descriptive identifier',
    ],
    ['interface names type', 'export interface Shape { size: number }', '`type`'],
    [
      'enum names a union of string literals',
      'enum Mode { Read, Write }',
      'union of string literals',
    ],
    [
      'namespace names a module with named exports',
      'namespace Tools { export const a = 1; }',
      'named exports',
    ],
    ['class names Error subclasses', 'class Service { run() {} }', '`Error` subclasses'],
    [
      'class expression names Error subclasses',
      'const Service = class { run() {} };',
      '`Error` subclasses',
    ],
    ['arrow function names the function keyword', 'const read = () => 1;', '`function` keyword'],
    [
      'function expression names the function keyword',
      'const read = function () { return 1; };',
      '`function` keyword',
    ],
    [
      'default export names a named export',
      'export default function read() { return 1; }',
      'named export',
    ],
    [
      'default specifier names a named export',
      'const read = 1; export { read as default };',
      'named export',
    ],
    [
      'else after return names early return',
      'function read(a) { if (a) { return 1; } else { return 2; } }',
      'return early',
    ],
    [
      'else-if after return names early return',
      'function read(a) { if (a) { return 1; } else if (a > 1) { return 2; } return 3; }',
      'return early',
    ],
    ['nested ternary names early returns', 'const value = a ? 1 : b ? 2 : 3;', 'early returns'],
    ...['src/main/shared/x.ts', 'src/x.ts'].flatMap((filename) =>
      [
        ['for(;;)', 'for (let i = 0; i < 3; i++) { run(i); }', FOR_OF],
        ['for...in', 'for (const key in record) { run(key); }', FOR_OF],
        ['while', 'while (queue.length > 0) { run(queue.pop()); }', FOR_OF],
        ['do-while', 'do { run(); } while (more());', FOR_OF],
        ['forEach', 'items.forEach((item) => run(item));', FOR_OF],
        ['then chain', 'fetchOne().then((value) => use(value));', 'async/await'],
        ['catch chain', 'fetchOne().catch((error) => use(error));', 'try/catch'],
        ['finally chain', 'fetchOne().finally(() => done());', 'async/await'],
        ['loose equality', 'const same = a == b;', "'==='"],
        ['loose inequality', 'const differs = a != b;', "'!=='"],
      ].map(([form = '', banned = '', allowed = '']) => [
        `${filename} ${form} names ${allowed}`,
        banned,
        allowed,
        filename,
      ]),
    ),
  ].map(strictCase),
  {
    name: 'floating promise in shared code names awaiting it',
    config: typedStrictPolicy,
    filename: typedFixture,
    banned: 'export async function load() { return 1; }\nexport function run() { load(); }',
    allowed: 'awaited',
  },
  {
    name: 'non-exhaustive switch names exhaustive handling',
    config: typedStrictPolicy,
    filename: typedFixture,
    banned:
      "type Shape = { kind: 'a' } | { kind: 'b' };\nexport function read(shape: Shape) { switch (shape.kind) { case 'a': return 1; } return 0; }",
    allowed: 'exhaustive',
  },
  ...[
    ['partial union test names the switch', 'switch'],
    ['partial union test names the Record lookup', 'Record<Union, boolean>'],
  ].map(([name = '', allowed = '']) => ({
    name,
    config: typedStrictPolicy,
    filename: typedFixture,
    banned:
      "type Kind = 'a' | 'b' | 'c';\nexport const isEarly = (kind: Kind) => kind === 'a' || kind === 'b';",
    allowed,
  })),
  ...[
    ['forwarding wrapper names the direct call', 'call `fetchOne` directly'],
    ['forwarding wrapper names the re-export', 'export { fetchOne as readOne }'],
  ].map(([name = '', allowed = '']) => ({
    name,
    config: typedStrictPolicy,
    filename: typedFixture,
    banned:
      'export function fetchOne(id: string): string { return id; }\nexport function readOne(id: string): string { return fetchOne(id); }',
    allowed,
  })),
  {
    name: 'forwarding method alias names the direct call',
    config: typedStrictPolicy,
    filename: typedFixture,
    banned:
      'export class Cart {\n  sum(items: string[]): number { return items.length; }\n  total(items: string[]): number { return this.sum(items); }\n}',
    allowed: 'call `sum` directly and delete `total`',
  },
  {
    name: 'forwarding method alias of a less visible method names the rename',
    config: typedStrictPolicy,
    filename: typedFixture,
    banned:
      'export class Cart {\n  private sum(items: string[]): number { return items.length; }\n  total(items: string[]): number { return this.sum(items); }\n}',
    allowed: 'rename `sum` to `total` and delete the alias',
  },
  ...signatureFailureMessageCases({
    typedConfig: typedStrictPolicy,
    typedFile: typedFixture,
  }),
  ...domainFailureMessageCases,
  {
    name: 'domain recursion names flatMap',
    config: strictSyntaxPolicy,
    filename: 'src/main/features/billing/domain/total.ts',
    banned: 'function total(items) { return items.length === 0 ? 0 : 1 + total(items.slice(1)); }',
    allowed: 'flatMap',
  },
  {
    name: 'domain arrow recursion names flatMap',
    config: strictSyntaxPolicy,
    filename: 'src/main/features/billing/domain/walk.ts',
    banned: 'const walk = (node) => node.children.flatMap((child) => walk(child));',
    allowed: 'flatMap',
  },
  {
    name: 'domain throw names the discriminated-union result',
    config: strictDomainPolicy,
    filename: 'src/main/features/billing/domain/parse.ts',
    banned: 'function parse(input) { if (!input) { throw new Error("empty"); } return input; }',
    allowed: 'discriminated-union failure result',
  },
  ...adapterSyntaxFailureMessageCases,
  ...adapterFailureMessageCases,
  {
    name: 'composition-root branch names the feature adapters',
    config: strictCompositionRootConfig,
    filename: 'src/main/composition-root.ts',
    banned:
      'export function titleOf(book) { if (book === undefined) { return undefined; } return book.title; }',
    allowed: "feature's adapters/",
  },
  {
    name: 'composition-root branch names when an exception fits',
    config: strictCompositionRootConfig,
    filename: 'src/main/composition-root.ts',
    banned: 'export function titleOf(book) { return book?.title ?? "none"; }',
    allowed: 'An exception fits only when this branch belongs here',
  },
  {
    name: 'construction in a factory-named file names the composition root',
    config: strictCompositionRootConfig,
    filename: 'src/main/widget-factory.ts',
    banned: 'const client = new WidgetClient();',
    allowed: 'only in the composition root',
  },
  {
    name: 'construction in a feature names passing it in as a parameter',
    config: strictCompositionRootConfig,
    filename: 'src/main/features/auth/handler.ts',
    banned: 'const client = new WidgetClient();',
    allowed: 'pass it in as a parameter',
  },
  {
    name: 'module-level let names const',
    config: strictCompositionRootConfig,
    filename: 'src/main/state.ts',
    banned: 'let counter = 0;',
    allowed: "use 'const'",
  },
  ...testFailureMessageCases,
  {
    name: 'cognitive complexity names smaller functions',
    config: cognitiveComplexityConfig,
    filename: 'src/fixture.ts',
    banned: 'export function pick(a: boolean) { if (a) { return 1; } return 0; }',
    allowed: 'smaller named functions',
  },
  ...i18nFailureMessageCases,
];

/** Every case, with the parts of the lint policy that the cases name read once each. */
export async function allFailureMessageCases(): Promise<FailureMessageCase[]> {
  return withPolicies([
    ...failureMessageCases,
    ...(await reactFailureMessageCases()),
    ...testHonestyFailureMessageCases,
  ]);
}
