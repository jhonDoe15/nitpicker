import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { removedAfterAll } from '../../../adapters/oxlint/test-support/engine-stub.mts';
import { createProject } from '../../../adapters/oxlint/test-support/oxlint-project.mts';
import type { EngineLinted } from './engine-lint.mts';
import { lintPolicy } from './policy-lint.mts';

const policyRoot = path.resolve(import.meta.dirname, '../../../../..');
const root = createProject('coding-standards-routes-', {
  'src/a.ts': 'export const = ;\n',
  'src/b.ts': 'export const b = 1;\n',
});
removedAfterAll(root);
const files = ['src/a.ts', 'src/b.ts'].map((file) => path.join(root, file));
const [broken = '', sound = ''] = files;
const soundResult = { filePath: sound, messages: [] };

async function fatalMessages(answer: EngineLinted): Promise<readonly [string, string[]][]> {
  const results = await lintPolicy({
    root,
    policyRoot,
    files,
    environment: {},
    engine: () => Promise.resolve(answer),
  });
  return results.map(({ filePath, messages }) => [
    path.relative(root, filePath),
    messages.filter(({ fatal }) => fatal === true).map(({ message }) => message),
  ]);
}

describe('what a coding-standards lint makes of the answer of the engine', () => {
  it("reports the parser's own error for a file that does not parse", async () => {
    const unparsed = [{ file: broken, reason: 'Unexpected token' }];

    expect(await fatalMessages({ results: [soundResult], unparsed })).toEqual([
      ['src/a.ts', ['Parsing error: Variable declaration expected.']],
      ['src/b.ts', []],
    ]);
  });

  it('reports a file that only the engine refuses as unread, never as clean', async () => {
    const unparsed = [{ file: sound, reason: 'cannot read the file' }];

    expect(await fatalMessages({ results: [], unparsed })).toEqual([
      ['src/b.ts', ["nitpicker's engine cannot read this file: cannot read the file"]],
    ]);
  });

  it('keeps the results alone when every file was read', async () => {
    expect(await fatalMessages({ results: [soundResult], unparsed: [] })).toEqual([
      ['src/b.ts', []],
    ]);
  });
});
