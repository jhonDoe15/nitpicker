import ts from 'typescript';
import { describe, expect, it } from 'vitest';
import { parseDiagnosticsOf } from './analysis-views.mts';

describe('parse diagnostics of a source file', () => {
  it('are those of the parser, and none for a tree built without it', () => {
    const parsed = ts.createSourceFile('a.ts', 'const = ;', ts.ScriptTarget.Latest, true);
    const built = ts.factory.createSourceFile(
      [],
      ts.factory.createToken(ts.SyntaxKind.EndOfFileToken),
      ts.NodeFlags.None,
    );

    expect([parseDiagnosticsOf(parsed).length, parseDiagnosticsOf(built)]).toEqual([1, []]);
  });
});
