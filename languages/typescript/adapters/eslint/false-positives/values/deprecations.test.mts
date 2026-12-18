import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { keptNeedles, reviewed } from '../test-support/reports.mts';

const RULE = '@typescript-eslint/no-deprecated';
const root = mkdtempSync(path.join(tmpdir(), 'deprecated-'));
writeFileSync(
  path.join(root, 'paths.ts'),
  `/**
 * @deprecated Use {@link targetPaths} and
 * {@link findOwnPaths | the own finder} instead.
 */
export interface Paths { dir: string }
`,
);

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const SOURCE = `import type { Paths } from './paths';

/** @deprecated Use {@link locate} instead. */
export function findAll(dir: string): Paths {
  return { dir } satisfies Paths;
}

export class Store {
  /** @deprecated Read {@link Store.items} instead. */
  list(): Paths[] { return []; }
}

export function newCode(): Paths { return { dir: '' }; }
`;

describe('no-deprecated inside deprecated declarations', () => {
  it('drops references inside a deprecated function or method', () => {
    const reports = [
      { needle: 'Paths', occurrence: 1 },
      { needle: 'Paths', occurrence: 2 },
      { needle: 'Paths', occurrence: 3 },
    ];
    expect(keptNeedles('src/find.ts', SOURCE, RULE, reports, root)).toStrictEqual([]);
  });

  it('keeps references in code that is not deprecated', () => {
    const reports = [{ needle: 'Paths', occurrence: 4 }];
    expect(keptNeedles('src/find.ts', SOURCE, RULE, reports, root)).toHaveLength(1);
  });

  it('keeps references in a default value of a deprecated parameter', () => {
    const source = 'export function run(/** @deprecated */ first = oldValue()) { return first; }\n';
    const reports = [{ needle: 'oldValue' }];
    expect(keptNeedles('src/run.ts', source, RULE, reports, root)).toHaveLength(1);
  });

  it('fills in the names that {@link} tags left empty in the message', () => {
    const text = '`Paths` is deprecated. Use  and  instead.';
    const messages = reviewed(
      'paths-user.ts',
      SOURCE,
      RULE,
      [
        { needle: 'Paths', occurrence: 4, text },
        { needle: 'Paths', occurrence: 4, text },
      ],
      root,
    );
    const repaired = '`Paths` is deprecated. Use targetPaths and the own finder instead.';
    expect(messages.map((message) => fieldOf(message, 'message'))).toStrictEqual([
      repaired,
      repaired,
    ]);
  });

  it('reads the deprecation from a declaration of the same file, skipping unnamed ones', () => {
    const source = `export default function () { return 1; }
export class Quoted { 'odd name'() { return 1; } }
/** @deprecated First, use {@link first}. */
export interface Twice { a: string }
/** @deprecated Second, use {@link second}. */
export interface Twice { b: string }
/** @deprecated Use {@link replacement} instead. */
export const oldThing = 1;
use(oldThing);
use(mixed as Twice);
`;
    const reports = [
      { needle: 'oldThing', occurrence: 1, text: '`oldThing` is deprecated. Use  instead.' },
      { needle: 'Twice', occurrence: 2, text: '`Twice` is deprecated. First, use .' },
    ];
    const messages = reviewed('src/local.ts', source, RULE, reports, root);
    expect(messages.map((message) => fieldOf(message, 'message'))).toStrictEqual([
      '`oldThing` is deprecated. Use replacement instead.',
      '`Twice` is deprecated. First, use first.',
    ]);
  });

  it('leaves the message when the declaration is in a package or a missing file', () => {
    const source = `import { fromPackage } from 'some-package';
import { fromMissing } from './missing';
fromPackage();
fromMissing();
`;
    const reports = [
      { needle: 'fromPackage', occurrence: 1, text: '`fromPackage` is deprecated. Use  instead.' },
      { needle: 'fromMissing', occurrence: 1, text: '`fromMissing` is deprecated. Use  instead.' },
    ];
    const messages = reviewed('src/imports.ts', source, RULE, reports, root);
    expect(messages.map((message) => fieldOf(message, 'message'))).toStrictEqual(
      reports.map(({ text }) => text),
    );
  });

  it('leaves complete messages and unknown declarations as they are', () => {
    const complete = '`parse` is deprecated. Use the WHATWG URL API instead.';
    const unknown = '`Other` is deprecated. Use  instead.';
    const messages = reviewed(
      'src/find.ts',
      SOURCE,
      RULE,
      [
        { needle: 'newCode', text: complete },
        { needle: "dir: ''", text: unknown },
      ],
      root,
    );
    expect(messages.map((message) => fieldOf(message, 'message'))).toStrictEqual([
      complete,
      unknown,
    ]);
  });
});
