import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import {
  removeTypecheckProjects,
  ruleLines,
  typecheckFindings,
  typecheckProject,
} from './test-support/typecheck-project.mts';

afterEach(removeTypecheckProjects);

const OPTIONS = {
  strict: true,
  types: ['node'],
  lib: ['ES2023'],
  target: 'ES2023',
  module: 'ESNext',
  moduleResolution: 'Bundler',
};

const SETUP = [
  'declare global {',
  '  var ApiMock: { add(value: unknown): void };',
  '}',
  'const unused: number = "not checked here";',
  'export {};',
  '',
].join('\n');

const REQUEST_TYPES = [
  "declare module 'node:http' {",
  '  interface IncomingMessage {',
  '    session: { readonly user: string };',
  '  }',
  '}',
  'export {};',
  '',
].join('\n');

const SPEC = [
  "import type { IncomingMessage } from 'node:http';",
  'export function user(request: IncomingMessage): string {',
  '  ApiMock.add({});',
  '  return request.session.user;',
  '}',
  'export function typo(request: IncomingMessage): string {',
  '  NotDeclaredAnywhere.add({});',
  '  return request.sessoin.user;',
  '}',
  '',
].join('\n');

const EXPECTED = ['test/cart.test.ts:7 TS2304', 'test/cart.test.ts:8 TS2551'];

function repository(rootConfig: Readonly<Record<string, unknown>>): string {
  const root = typecheckProject({
    '.git/HEAD': 'ref: refs/heads/main\n',
    'tsconfig.json': JSON.stringify({ compilerOptions: OPTIONS, ...rootConfig }),
    'tests/setup.ts': SETUP,
    'types/http.d.ts': REQUEST_TYPES,
    'tests/helpers.ts': 'export const helper = 1;\n',
    'shop/src/cart.ts': 'export const cart: readonly string[] = [];\n',
    'shop/test/cart.test.ts': SPEC,
  });
  return path.join(root, 'shop');
}

describe('ambient declarations a parent tsconfig loads outside the package', () => {
  it('apply in a package that the parent tsconfig includes', async () => {
    const shop = repository({ include: ['shop', 'tests', 'types'] });

    expect(ruleLines(await typecheckFindings(shop))).toEqual(EXPECTED);
  });

  it('apply in a package that the parent tsconfig does not include', async () => {
    const shop = repository({ include: ['tests', 'types'] });

    expect(ruleLines(await typecheckFindings(shop))).toEqual(EXPECTED);
  });
});
