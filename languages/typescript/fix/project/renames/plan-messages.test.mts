import { describe, expect, it } from 'vitest';
import type { MemoryFiles } from '../test-support/memory-project.mts';
import { answered, type Asked } from '../test-support/planned-request.mts';
import { planMessage as planName } from './naming-convention.mts';
import { planMessage as planShim } from './no-compatibility-shim.mts';

const NAME = 'src/a.ts';
const DECLINED_FORM = { declined: 'the alias has a form --fix does not rewrite' };
const NOT_COVERED = { declined: 'a reference sits in a file --fix does not cover' };

function shim(source: string, at: string, overrides: Partial<Asked> = {}) {
  return answered(
    planShim,
    { [NAME]: source },
    {
      name: NAME,
      messageId: 'aliasExport',
      message: '`other` is a second exported name for `value`',
      start: source.indexOf(at),
      ...overrides,
    },
  );
}

describe('the compatibility shim plan', () => {
  it.each([{ messageId: 'deprecatedTag' }, { message: 'something else' }])(
    'leaves a report that names no alias: %j',
    (overrides) => {
      expect(shim('export const value = 1;\n', 'export', overrides)).toBeUndefined();
    },
  );

  it.each([
    ['a file outside the project', 'export const value = 1;\n', 'export', { name: 'src/no.ts' }],
    ['a statement that declares no alias', 'export function other() {}\n', 'export', {}],
    ['a position with no export', 'export const value = 1;\n', 'value', {}],
    ['a re-export', "export { value as other } from './b.js';\n", 'value', {}],
  ])('declines %s', (_name, source, at, overrides) => {
    expect(shim(source, at, overrides)).toEqual(DECLINED_FORM);
  });

  it('deletes a type alias', () => {
    const source = 'export type value = 1;\nexport type other = value;\n';

    expect(shim(source, 'export type other')).toEqual({
      edits: [{ type: 'replace', path: NAME, start: 23, end: 50, text: '' }],
    });
  });

  const VALUE = 'export const value = 1;\n';

  it('keeps the other names of an export list and its type keyword', () => {
    const source = 'type value = 1;\nexport type { value };\nexport type { value as other };\n';

    expect(shim(source, 'value as other')).toEqual({
      edits: [{ type: 'replace', path: NAME, start: 39, end: 71, text: '' }],
    });
  });

  it('writes the list without the alias', () => {
    const source = `${VALUE}export { value as kept };\nexport { value as other, value as more };\n`;

    expect(shim(source, 'value as other')).toEqual({
      edits: [
        { type: 'replace', path: NAME, start: 50, end: 91, text: 'export { value as more };' },
      ],
    });
  });

  it('declines when a rename cannot reach a covered file', () => {
    const source = `${VALUE}export const other = value;\n`;

    expect(shim(source, 'export const other', { accepts: () => false })).toEqual(NOT_COVERED);
  });

  it('declines when an importer reads the alias by a key', () => {
    const files: MemoryFiles = {
      [NAME]: `${VALUE}export const other = value;\n`,
      'src/use.ts': "import * as all from './a.js';\nall['other'];\n",
    };
    const asked = {
      name: NAME,
      messageId: 'aliasExport',
      message: '`other` is a second exported name for `value`',
      start: VALUE.length,
    };

    expect(answered(planShim, files, asked)).toEqual({
      declined: 'src/use.ts reads the export by a string key',
    });
  });
});

describe('the naming convention plan', () => {
  const MESSAGE = 'Variable name `bad_name` must match one of the following formats: camelCase';

  function naming(message: string, accepts = (): boolean => true) {
    const source = 'const bad_name = 1;\n';
    return answered(
      planName,
      { [NAME]: source },
      { name: NAME, message, messageId: 'doesNotMatchFormat', start: 6, accepts },
    );
  }

  it('leaves a message it cannot read', () => {
    expect(naming('something else')).toBeUndefined();
  });

  it('leaves a format it cannot convert to', () => {
    expect(naming(MESSAGE.replace('camelCase', 'unheard-of'))).toBeUndefined();
  });

  it('declines when the file is not covered', () => {
    expect(naming(MESSAGE, () => false)).toEqual(NOT_COVERED);
  });
});
