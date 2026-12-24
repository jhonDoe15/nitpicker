import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryProjectMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { withoutInteropErrors } from './namespace-imports.mts';

const writtenProject = temporaryProjectMaker('nitpicker-namespace-imports-');

describe('the errors of a project without interop', () => {
  it('stay TypeScript 7’s when TypeScript 6 cannot check the project', () => {
    const root = writtenProject({
      'tsconfig.json': '{"compilerOptions":{"lib":["es5"],"types":[]},"files":["a.ts"]}',
      'a.ts': 'export const a = 1;\n',
    });
    const native = [
      {
        category: typescriptApi().DiagnosticCategory.Error,
        code: 2349,
        file: undefined,
        start: undefined,
        length: undefined,
        messageText: 'This expression is not callable.',
      },
    ];

    expect(
      withoutInteropErrors(native, {
        configPath: path.join(root, 'tsconfig.json'),
        reportsFile: () => {
          throw new Error('crashed');
        },
      }),
    ).toBe(native);
  });
});
