import { afterEach, describe, expect, it } from 'vitest';
import {
  removeTypecheckProjects,
  ruleLines,
  typecheckFindings,
  typecheckProject,
} from './test-support/typecheck-project.mts';

afterEach(removeTypecheckProjects);

const TSCONFIG = JSON.stringify({
  compilerOptions: {
    strict: true,
    noEmit: true,
    types: [],
    lib: ['ES2023'],
    target: 'ES2023',
    module: 'NodeNext',
  },
  include: ['src'],
});

const BROKEN = [
  "import type { Registry } from '@acme/not-built';",
  "import { readRows } from '@acme/not-built/rows';",
  'export const registry: Registry = {',
  '  add(id, handler) {},',
  '};',
  'export const names = readRows().map(({ name }) => name);',
  'export function size(value: unknown): number {',
  '  return isList(value) ? value.length : 0;',
  '}',
  'declare function isList(value: unknown): value is Registry;',
  '// @ts-expect-error the registry takes a string id',
  'registry.add(1, 2);',
  '',
].join('\n');

const PLAIN = [
  'export const identity = (value) => value;',
  'export const first = ({ name }) => name;',
  '// @ts-expect-error nothing is wrong here',
  'export const answer: number = 42;',
  '',
].join('\n');

describe('typecheck follow-on errors of an unresolved import', () => {
  it('reports the unresolved imports only, and keeps the same errors in a file without one', async () => {
    const root = typecheckProject({
      'tsconfig.json': TSCONFIG,
      'src/broken.ts': BROKEN,
      'src/plain.ts': PLAIN,
    });

    expect(ruleLines(await typecheckFindings(root))).toEqual([
      'src/broken.ts:1 TS2307',
      'src/broken.ts:2 TS2307',
      'src/plain.ts:1 TS7006',
      'src/plain.ts:2 TS7031',
      'src/plain.ts:3 TS2578',
    ]);
  });
});
