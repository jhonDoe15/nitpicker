import type TypeScript from 'typescript';
import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../typed/typescript-program.mts';
import { type Declaration, typeParameterFinding, untypedFinding } from './untyped.mts';

const ts = typescriptApi();

function declarationIn(code: string, wanted: (node: TypeScript.Node) => node is Declaration) {
  const sourceFile = ts.createSourceFile('a.ts', code, ts.ScriptTarget.Latest, true);
  const pending: TypeScript.Node[] = [sourceFile];
  for (const node of pending) {
    if (wanted(node)) {
      return { declaration: node, sourceFile };
    }
    ts.forEachChild(node, (child) => {
      pending.push(child);
    });
  }
  throw new Error(`No declaration in ${code}`);
}

describe('the kind of an untyped declaration', () => {
  it('is unknown for a signature without a body', () => {
    const { declaration } = declarationIn('type F = () => void;', ts.isFunctionTypeNode);

    expect(untypedFinding(declaration)).toBeUndefined();
  });

  it('is unknown for a function that returns nothing', () => {
    const { declaration } = declarationIn('function f() { return; }', ts.isFunctionDeclaration);

    expect(untypedFinding(declaration)).toBeUndefined();
  });
});

describe('a declaration without a type parameter', () => {
  it.each([
    ['const { a } = b;', ts.isBindingElement],
    ['const a: T = b;', ts.isVariableDeclaration],
  ])('is not one for %s', (code, wanted) => {
    const { declaration, sourceFile } = declarationIn(code, wanted);

    expect(typeParameterFinding(declaration, sourceFile)).toBeUndefined();
  });
});
