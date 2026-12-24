import type TypeScript from 'typescript';
import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../../../../adapters/typed/typescript-program.mts';
import { bodyOf, lineSpanOf, paired } from './extract-types.mts';

const ts = typescriptApi();

function bodilessFunction(): TypeScript.FunctionDeclaration {
  const source = ts.createSourceFile('a.ts', 'function a();', ts.ScriptTarget.Latest, true);
  const [unit] = source.statements.filter((node) => ts.isFunctionDeclaration(node));
  if (unit === undefined) {
    throw new TypeError('No function');
  }
  return unit;
}

describe('lineSpanOf', () => {
  it('reads the line range of a run', () => {
    expect(lineSpanOf({ start: 2, end: 5, side: 'a' })).toEqual({ start: 2, end: 5 });
  });

  it.each([[undefined], [{ start: 1 }], [{ end: 1 }]])('rejects %j', (run) => {
    expect(() => lineSpanOf(run)).toThrow(
      new TypeError('A partial run of a near-duplicate finding has no line range'),
    );
  });
});

describe('paired', () => {
  it('stops at the end of the shorter side', () => {
    expect(paired([1, 2], [3])).toEqual([[1, 3]]);
  });
});

describe('bodyOf', () => {
  it('is the unit itself when it has no body', () => {
    const unit = bodilessFunction();
    expect(bodyOf(unit)).toBe(unit);
  });
});
