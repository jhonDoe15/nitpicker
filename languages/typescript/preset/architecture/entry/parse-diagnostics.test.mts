import ts from 'typescript';
import { describe, expect, it } from 'vitest';
import { parseDiagnosticsOf } from '../typed/syntax-views.mts';

describe('parseDiagnosticsOf', () => {
  it('returns the syntax errors of a parsed file', () => {
    const file = ts.createSourceFile('broken.ts', 'const = ;', ts.ScriptTarget.Latest);

    expect(parseDiagnosticsOf(file)).toHaveLength(1);
  });

  it('returns none for a file that was built rather than parsed', () => {
    const file = ts.factory.createSourceFile(
      [],
      ts.factory.createToken(ts.SyntaxKind.EndOfFileToken),
      ts.NodeFlags.None,
    );

    expect(parseDiagnosticsOf(file)).toEqual([]);
  });
});
