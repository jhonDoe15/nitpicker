import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { writeFileTree } from '../../../adapters/test-support/file-tree.mts';
import { realDirectoryMaker } from '../../../adapters/test-support/temporary-roots.mts';
import { parsedConfig } from './parsed-config.mts';

const temporaryDirectory = realDirectoryMaker(afterAll);

function parsed(compilerOptions: object) {
  const root = temporaryDirectory('nitpicker-contract-config-');
  writeFileTree(root, {
    'a.ts': 'export const a = 1;\n',
    'tsconfig.json': JSON.stringify({ compilerOptions }),
  });
  return parsedConfig(path.join(root, 'tsconfig.json'));
}

describe('the config of the contract check', () => {
  it('may set an option only TypeScript 7 knows', () => {
    expect(parsed({ checkers: 4 }).fileNames).toHaveLength(1);
  });

  it.each([
    ['includes only files a build makes', { include: ['generated'] }],
    ['lists no files', { files: [] }],
  ])('may be one that %s', (_case, config) => {
    const root = temporaryDirectory('nitpicker-contract-config-');
    writeFileTree(root, { 'tsconfig.json': JSON.stringify(config) });

    expect(parsedConfig(path.join(root, 'tsconfig.json')).fileNames).toEqual([]);
  });

  it('may not be broken JSON', () => {
    const root = temporaryDirectory('nitpicker-contract-config-');
    writeFileTree(root, { 'tsconfig.json': '{ "compilerOptions": ' });

    expect(() => parsedConfig(path.join(root, 'tsconfig.json'))).toThrow(/expected/u);
  });

  it('may not set an unknown option', () => {
    expect(() => parsed({ nope: true })).toThrow(/^Unknown compiler option 'nope'\.$/u);
  });
});
