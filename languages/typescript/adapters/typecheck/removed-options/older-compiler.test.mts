import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { knownToCompiler } from './older-compiler.mts';

const ts = typescriptApi();

const unknown = (option: string, code = 5023) => ({
  code,
  category: ts.DiagnosticCategory.Error,
  file: undefined,
  start: undefined,
  length: undefined,
  messageText: `Unknown compiler option '${option}'.`,
});

describe('the options an older compiler of the project does not know', () => {
  it('drops the ones nitpicker added', () => {
    const errors = ['noCheck', 'noUncheckedSideEffectImports', 'isolatedDeclarations'].map(
      (option) => unknown(option),
    );

    expect(knownToCompiler(ts, errors)).toEqual([]);
  });

  it("keeps the project's own unknown options and every other error", () => {
    const errors = [unknown('strictt'), unknown('noCheck', 5024)];

    expect(knownToCompiler(ts, errors)).toEqual(errors);
  });
});
