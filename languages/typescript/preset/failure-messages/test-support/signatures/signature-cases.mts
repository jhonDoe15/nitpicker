import type { FailureMessageCase, SignatureOptions } from '../typed/case-types.mts';
import { strictSyntaxPolicy } from '../../../eslint-config/test-support/strict-scopes.mts';

function syntaxCase([name = '', banned = '', allowed = '']: string[]): FailureMessageCase {
  return { name, config: strictSyntaxPolicy, filename: 'src/fixture.ts', banned, allowed };
}

export function signatureFailureMessageCases({
  typedConfig,
  typedFile,
}: SignatureOptions): FailureMessageCase[] {
  return [
    ...[
      [
        'optional boolean parameter names the required boolean',
        'export function run(force?: boolean) { return force; }',
        'required `boolean`',
      ],
      [
        'boolean or undefined names a union of string literals',
        'export type Options = { force: boolean | undefined };',
        "'on' | 'off' | 'auto'",
      ],
      [
        'deprecated doc tag names deleting the old API',
        '/** @deprecated use load */\nexport function fetchUser() { return 1; }',
        'update its callers to the replacement',
      ],
      [
        'second exported name names the single name',
        'export function load() { return 1; }\nexport const fetchUser = load;',
        'update its callers to import `load`',
      ],
    ].map(syntaxCase),
    ...[
      [
        'mutating a parameter array names the new value',
        'export function add(items: string[], item: string) { items.push(item); }',
        '[...items, item]',
      ],
      [
        'writing a parameter index names the copy',
        'export function put(items: string[]) { items[0] = "x"; }',
        'const copy = [...items]',
      ],
      [
        'falsy default names the nullish coalescing operator',
        'export function pick(limit: number | undefined) { return limit || 10; }',
        '`limit ?? DEFAULT_LIMIT`',
      ],
    ].map(([name = '', banned = '', allowed = '']) => ({
      name,
      config: typedConfig,
      filename: typedFile,
      banned,
      allowed,
    })),
  ];
}
