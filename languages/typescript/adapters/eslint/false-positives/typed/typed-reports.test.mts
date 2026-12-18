import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { messageAt } from '../test-support/reports.mts';
import { withoutTypedFalsePositives } from './typed-reports.mts';

const root = mkdtempSync(path.join(tmpdir(), 'typed-reports-'));
writeFileSync(
  path.join(root, 'tsconfig.json'),
  JSON.stringify({
    compilerOptions: {
      strict: true,
      target: 'es2022',
      module: 'nodenext',
      lib: ['es2022'],
      types: [],
    },
    include: ['*.ts'],
  }),
);

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const LOADERS = `type Loader = () => Promise<string>;
declare function onEach(items: readonly number[], run: (item: number) => void): void;
declare const mocked: { mockImplementation(run: () => Promise<{ id: number }>): void };

export const loaders: Record<string, Loader> = {
  fixed: async () => 'fixed',
  async named() { return 'named'; },
};
mocked.mockImplementation(async () => ({ id: 1 }));
export const load: Loader = async function () { return 'x'; };
export async function noPromise() { return 1; }
onEach([1], async (item) => { String(item); });
export const loose = async () => 1;
declare function run<T>(make: () => T): T;
declare function useCallback<T extends (...args: never[]) => unknown>(callback: T, deps: unknown[]): T;
run(async () => 2);
useCallback(async () => 3, []);
[1].map(async (item) => item);
Promise.all([1].map(async (value) => value));
new Promise<void>(async (resolve) => { resolve(); });
mocked.mockImplementation((async () => ({ id: 2 })));
`;

const TITLES = `declare function test(title: unknown, run: () => void): void;
enum Sku { Pro = 'pro', Team = 'team' }
const cases = [{ name: 'a' }];
for (const sku of [Sku.Pro, Sku.Team]) { test(sku, () => {}); }
for (const c of cases) { test(c.name, () => {}); }
declare const someObject: { id: number };
test(someObject, () => {});
test(42, () => {});
`;

function results(
  file: string,
  source: string,
  ruleId: string,
  needles: readonly string[],
  text = 'x',
) {
  writeFileSync(path.join(root, file), source);
  return [
    {
      filePath: path.join(root, file),
      messages: needles.map((needle) => ({
        ...messageAt(source, ruleId, { needle }),
        message: text,
      })),
    },
  ];
}

function keptLines(value: unknown): number[] {
  const files: unknown[] = Array.isArray(value) ? value : [];
  const messages: unknown = fieldOf(files[0], 'messages');
  const lines = (Array.isArray(messages) ? messages : []).map((message) =>
    fieldOf(message, 'line'),
  );
  return lines.filter((line) => typeof line === 'number');
}

const engine = findEngine(process.env);

describe.skipIf(engine === undefined)('type-aware report filters', () => {
  it('drops require-await where a Promise-returning function is expected', () => {
    const needles = [
      "async () => 'fixed'",
      'async named()',
      'async () => ({ id: 1 })',
      'async function ()',
      'async function noPromise',
      'async (item)',
      'async () => 1',
      'async () => 2',
      'async () => 3',
      'async (item) => item',
      'async (value)',
      'async (resolve)',
      'async () => ({ id: 2 })',
    ];
    const value = results('loaders.ts', LOADERS, '@typescript-eslint/require-await', needles);
    const kept = withoutTypedFalsePositives(value, { projectRoot: root, environment: process.env });
    expect(keptLines(kept)).toStrictEqual([11, 12, 13, 16, 17, 18, 19, 20]);
  });

  it('drops "Title must be a string" only for titles of a string type', () => {
    const needles = ['sku,', 'c.name', 'someObject,', '42'];
    const value = results(
      'titles.ts',
      TITLES,
      'jest/valid-title',
      needles,
      'Title must be a string',
    );
    const kept = withoutTypedFalsePositives(value, { projectRoot: root, environment: process.env });
    expect(keptLines(kept)).toStrictEqual([7, 8]);
  });
});
