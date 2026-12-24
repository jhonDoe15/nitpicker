import { typedIoProject } from '../../test-support/projects/typed-io-project.mts';
import { cases, typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-known-value-widening.mts';

const ruleTester = typescriptRuleTester();

function nameIn(code: string | undefined): string {
  return /const (\w+)/u.exec(code ?? '')?.[1] ?? '';
}

ruleTester.run('no-known-value-widening without types', rule, {
  valid: cases([
    'const handlers = { start: startHandler };',
    'const handlers = { start: startHandler } satisfies Record<string, Handler>;',
    'const counts: Record<string, number> = {};',
    'const { port } = { port: 80 };',
    "const labels: Record<'a' | 'b', string> = { a: 'A', b: 'B' };",
    'const labels: Record<Kind, string> = { a: 1 };',
    'let handlers: Record<string, Handler> = { start: startHandler };',
    'const handlers: Record<string, Handler> = { [name]: startHandler };',
    'const handlers: Record<string, Handler> = { ...defaults, start: startHandler };',
    'const handlers: Record<string, Handler> = { start: startHandler }; handlers[command]?.();',
    'export const handlers: Record<string, Handler> = { start: startHandler };',
    "const deps: Record<string, string> = { effect: 'latest' }; deps['@effect/cli'] = 'latest';",
    "const deps: Record<string, string> = { effect: 'latest' }; deps.vitest = 'latest';",
    'const deps: Record<string, string> = { effect: "1" }; delete deps.effect;',
    'const counts: Record<string, number> = { a: 1 }; counts.a++;',
    'const deps: Record<string, string> = { effect: "1" }; Object.assign(deps, extra);',
    'const value: unknown = JSON.parse(text);',
    'const value: unknown = input;',
    'const items: unknown = [];',
    'const user: { name: string } = { name: "a" };',
    'const shape: { [key: string]: number; size: number } = { size: 1 };',
    'function isUser(value: unknown): value is User { return true; } isUser(input);',
  ]),
  invalid: [
    ...[
      [
        'const handlers: Record<string, Handler> = { start: startHandler };',
        'Record<string, Handler>',
      ],
      [
        'const handlers: Record<string, Handler> = { start: startHandler }; handlers["start"](); handlers.start();',
        'Record<string, Handler>',
      ],
      [
        'const handlers: Record<string, Handler> = { start: startHandler }; const other = handlers ? 1 : 2; other[command];',
        'Record<string, Handler>',
      ],
      ['const byKey: Record<PropertyKey, number> = { a: 1, b: 2 };', 'Record<PropertyKey, number>'],
      ['const byKey: { [key: string]: number } = { a: 1 };', '{ [key: string]: number }'],
    ].map(([code, annotation]) => ({
      code: code ?? '',
      errors: [{ messageId: 'dictionary' as const, data: { name: nameIn(code), annotation } }],
    })),
    ...[
      ['const config: unknown = { port: 80 };', 'unknown'],
      ['const config: object = { port: 80 };', 'object'],
      ['const config: {} = { port: 80 };', '{}'],
      ['const names: unknown = ["a"];', 'unknown'],
      ['const make: unknown = () => 1;', 'unknown'],
      ['const when: object = new Date();', 'object'],
      ['const label: unknown = `id`;', 'unknown'],
    ].map(([code, annotation]) => ({
      code: code ?? '',
      errors: [{ messageId: 'opaque' as const, data: { name: nameIn(code), annotation } }],
    })),
  ],
});

const { tester, typed } = typedIoProject('known-value-widening', 'export const none = 0;');

tester.run('no-known-value-widening with types', rule, {
  valid: [
    'export function a(text: string) { const value: unknown = JSON.parse(text); return value; }',
    'export function b(input: unknown) { const value: unknown = input; return value; }',
    "import { policy } from './none'; export const opaque: unknown = policy;",
    [
      'type User = { readonly name: string };',
      'function isUser(value: unknown): value is User { return typeof value === "object" && value !== null; }',
      'export function c(input: unknown, other: { id: number }) { return [isUser(input), isUser(other)]; }',
    ].join('\n'),
    [
      'type User = { readonly name: string };',
      'type Admin = { readonly level: number };',
      'function isUser(value: unknown): value is User { return typeof value === "object" && value !== null; }',
      'export function d(account: User | Admin) { return isUser(account); }',
    ].join('\n'),
    [
      'type User = { readonly name: string };',
      'function isUser(value: User | undefined): value is User { return value !== undefined; }',
      'export function e(user: User) { return isUser(user); }',
    ].join('\n'),
    ...[
      'function isUser(value: unknown, extra?: number): value is User { return extra === undefined; }',
      'function isUser({ name }: { name: string }): value is User { return name === ""; }',
      'function isUser(value: unknown): boolean { return value !== undefined; }',
      'function isUser(value: unknown): asserts value is User { return; }',
      'function isUser(value: unknown): other is User { return true; }',
      'function isUser(value: unknown): this is User { return true; }',
      'const isUser = makeGuard();',
      'let isUser = (value: unknown): value is User => true;',
      'declare const isUser: (value: unknown) => value is User;',
      "import { isUser } from './none';",
    ].map((guard) =>
      [
        'type User = { readonly name: string };',
        guard,
        'export function f(user: User) { return isUser(user); }',
      ].join('\n'),
    ),
    'type User = { readonly name: string }; export function g(user: User) { return missing(user); }',
    'type User = { readonly name: string }; declare const api: { isUser(v: unknown): v is User }; export function h(user: User) { return api.isUser(user); }',
    'type User = { readonly name: string }; function isUser(value: unknown): value is User { return true; } export function i(user: User) { return isUser(user, 1); }',
  ].map((code) => typed(code)),
  invalid: [
    {
      ...typed(
        'export function a(port: number) { const config: unknown = { port }; return config; }',
      ),
      errors: [{ messageId: 'opaque', data: { name: 'config', annotation: 'unknown' } }],
    },
    {
      ...typed('export function b(items: string[]) { const list: object = items; return list; }'),
      errors: [{ messageId: 'opaque', data: { name: 'list', annotation: 'object' } }],
    },
    {
      ...typed(
        [
          'type User = { readonly name: string };',
          'function isUser(value: unknown): value is User { return typeof value === "object" && value !== null; }',
          'const isNamed = (value: unknown): value is User => typeof value === "object";',
          'const isShaped = function (value: unknown): value is User { return value !== null; };',
          'export function c(user: User) { return isUser(user) && isNamed({ name: "a" }) && isShaped(user); }',
        ].join('\n'),
      ),
      errors: [
        {
          messageId: 'knownPredicate',
          data: { predicate: 'isUser', argument: 'user', type: 'User' },
        },
        {
          messageId: 'knownPredicate',
          data: { predicate: 'isNamed', argument: '{ name: "a" }', type: 'User' },
        },
        {
          messageId: 'knownPredicate',
          data: { predicate: 'isShaped', argument: 'user', type: 'User' },
        },
      ],
    },
  ],
});

tester.run('no-known-value-widening where the annotation is needed', rule, {
  valid: [
    [
      "type Row = { readonly severity: 'error' | 'warn' };",
      'declare function cruise(set: { rows: Row[] }): void;',
      "export function a() { const set: object = { rows: [{ severity: 'error' }] }; cruise(set as never); cruise(set); }",
    ].join('\n'),
    [
      'export function b(key: string, given?: Record<string, string>) {',
      "  const HOSTS: Record<string, string> = { a: 'a' };",
      '  const hosts = given ?? HOSTS;',
      '  return hosts[key];',
      '}',
    ].join('\n'),
  ].map((code) => typed(code)),
  invalid: [
    {
      ...typed(
        'declare function log(value: object): void; export function c(port: number) { const config: object = { port }; log(config); }',
      ),
      errors: [{ messageId: 'opaque', data: { name: 'config', annotation: 'object' } }],
    },
    {
      ...typed(
        "export function d() { const HOSTS: Record<string, string> = { a: 'a' }; const hosts = HOSTS; return hosts.a; }",
      ),
      errors: [
        { messageId: 'dictionary', data: { name: 'HOSTS', annotation: 'Record<string, string>' } },
      ],
    },
  ],
});
