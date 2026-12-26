import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { writeFileTree } from '../test-support/file-tree.mts';
import { realDirectoryMaker } from '../test-support/temporary-roots.mts';
import { typescriptApi } from '../typed/typescript-program.mts';
import { readCompilerConfigs } from './compiler.mts';
import { diagnosticCounts } from './diagnostics.mts';

const ts = typescriptApi();
const temporaryDirectory = realDirectoryMaker(afterAll);

function project(files: Readonly<Record<string, string>>): string {
  const root = temporaryDirectory('nitpicker-mutation-compiler-');
  writeFileTree(root, { 'src/a.ts': 'export const a = 1;\n', ...files });
  return path.join(root, 'tsconfig.json');
}

describe('the compiler configs of a mutation run', () => {
  it.each([
    ['text that is not JSON', '{', /^'\}' expected\.$/u],
    ['an unknown option', '{"compilerOptions":{"nope":1}}', /^Unknown compiler option 'nope'\.$/u],
  ])('refuses a config with %s', (_name, text, message) => {
    const config = project({ 'tsconfig.json': text });

    expect(() => readCompilerConfigs(config)).toThrow(message);
  });

  it('reads a config with an option only TypeScript 7 knows', () => {
    const config = project({ 'tsconfig.json': '{"compilerOptions":{"checkers":4}}' });

    expect(readCompilerConfigs(config)).toHaveLength(1);
  });

  it('reads a config that two others reference only once', () => {
    const config = project({
      'tsconfig.json': '{"files":[],"references":[{"path":"./a"},{"path":"./b"}]}',
      'a/tsconfig.json': '{"files":["../src/a.ts"],"references":[{"path":"../b"}]}',
      'b/tsconfig.json': '{"files":["../src/a.ts"]}',
    });

    expect(readCompilerConfigs(config)).toHaveLength(3);
  });
});

describe('the key of a diagnostic without a file', () => {
  it('holds its code and message', () => {
    const diagnostic = {
      category: ts.DiagnosticCategory.Error,
      code: 1,
      file: undefined,
      start: undefined,
      length: undefined,
      messageText: 'global',
    };

    expect([...diagnosticCounts([diagnostic])]).toEqual([['[1,null,null,"global"]', 1]]);
  });
});
