import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { definingModules } from '../../copied-constants/defining-modules.mts';
import { exportedConstants } from '../../copied-constants/exported-constants.mts';
import { writeProjectFiles } from '../../../../test-support/temporary-projects.mts';

const FILES = {
  'src/literals.ts': [
    'export const NEGATED = -25 as const;',
    'export const NOT_A_NUMBER = -offset;',
    'export declare const MISSING: number;',
    'export const { DESTRUCTURED } = source;',
    'export class Limits {',
    '  plain = 5;',
    '  static readonly COMPUTED_AT_RUNTIME = compute();',
    '  static readonly NO_VALUE: number;',
    '  static readonly KEPT = 7;',
    '}',
    'export default class {}',
  ].join('\n'),
  'src/barrel.ts': [
    "export * from './named';",
    "export * as space from './named';",
    "export * from 'not-installed';",
    "export { Missing } from './nowhere';",
  ].join('\n'),
  'src/named.ts': [
    'export default function () {}',
    'export enum Color { Red }',
    'export interface Shape {}',
    'export class Widget {}',
    'export const SIZE = 12;',
  ].join('\n'),
  'src/assigned.ts': 'const value = 1;\nexport default value;',
  'src/listed.ts': 'const A_LIMIT = 3;\nexport { A_LIMIT as B_LIMIT, unknown };',
};

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-exported-constants-'));

beforeAll(() => {
  writeProjectFiles(root, FILES);
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function constantsOf(file: string): [string, unknown][] {
  return [...exportedConstants(path.join(root, file), { root })];
}

function definersOf(file: string, names: string[]): string[] {
  const found = definingModules(path.join(root, file), names, { root });
  return [...found].map((each) => path.relative(root, each).replaceAll('\\', '/'));
}

describe('exportedConstants', () => {
  it('keeps only the constants whose value is written as a literal', () => {
    expect(constantsOf('src/literals.ts')).toEqual([
      ['NEGATED', { kind: 'number', value: -25 }],
      ['Limits.KEPT', { kind: 'number', value: 7 }],
    ]);
  });

  it('follows star re-exports, not namespaces or missing modules', () => {
    expect(constantsOf('src/barrel.ts')).toEqual([['SIZE', { kind: 'number', value: 12 }]]);
  });

  it('reads nothing from a file that is not there', () => {
    expect(constantsOf('src/nowhere.ts')).toEqual([]);
  });

  it('reads a renamed export list', () => {
    expect(constantsOf('src/listed.ts')).toEqual([['B_LIMIT', { kind: 'number', value: 3 }]]);
  });

  it('skips a declaration file outside the root', () => {
    expect(constantsOf('../outside.d.ts')).toEqual([]);
  });
});

describe('definingModules', () => {
  it.each([
    ['src/barrel.ts', ['Color', 'Widget', 'SIZE'], ['src/named.ts']],
    ['src/barrel.ts', ['default', 'Shape'], []],
    ['src/named.ts', ['default'], ['src/named.ts']],
    ['src/assigned.ts', ['default'], ['src/assigned.ts']],
    ['src/listed.ts', ['B_LIMIT'], ['src/listed.ts']],
  ])('finds in %s where %s are defined', (file, names, expected) => {
    expect(definersOf(file, names)).toEqual(expected);
  });
});
