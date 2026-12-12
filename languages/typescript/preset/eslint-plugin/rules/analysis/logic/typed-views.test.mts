import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import type TypeScript from 'typescript';
import { programOf } from '../../../test-support/parser-program.mts';
import { concatOperands, memberRoot, requiredLiteral } from '../../typed/node-views.mts';
import { everyResolvedPart, ts } from '../../typed/typescript-views.mts';

function expressionOf(code: string): TSESTree.Node {
  const statement = programOf(`(${code});`).body.at(0);
  if (statement?.type !== AST_NODE_TYPES.ExpressionStatement) {
    throw new TypeError('Expected an expression statement.');
  }
  return statement.expression;
}

function checkerFor(source: string) {
  const file = 'virtual.ts';
  const host = ts.createCompilerHost({});
  const program = ts.createProgram(
    [file],
    { noLib: true },
    {
      ...host,
      fileExists: (name) => name === file,
      readFile: (name) => (name === file ? source : undefined),
      getSourceFile: (name, version) =>
        name === file ? ts.createSourceFile(name, source, version, true) : undefined,
    },
  );
  const checker = program.getTypeChecker();
  const sourceFile = program.getSourceFile(file);
  return {
    checker,
    typeOf: (name: string): TypeScript.Type => {
      const found: TypeScript.Type[] = [];
      function visit(node: TypeScript.Node): void {
        if (ts.isParameter(node) && ts.isIdentifier(node.name) && node.name.text === name) {
          found.push(checker.getTypeAtLocation(node.name));
        }
        ts.forEachChild(node, visit);
      }
      if (sourceFile !== undefined) {
        visit(sourceFile);
      }
      const [type] = found;
      if (type === undefined) {
        throw new RangeError(`No parameter ${name}`);
      }
      return type;
    },
  };
}

describe('node views', () => {
  it('reads the literal a require call names', () => {
    expect(
      ["require('a')", 'require(name)', 'require()', "load('a')", "a.require('a')", '7'].map(
        (code) => requiredLiteral(expressionOf(code)),
      ),
    ).toEqual(['a', undefined, undefined, undefined, undefined, undefined]);
  });

  it('lists the operands a string is built from', () => {
    expect(
      [`\`\${a}b\${c}\``, 'a + b', 'a - b', 'a'].map(
        (code) => concatOperands(expressionOf(code))?.length,
      ),
    ).toEqual([2, 2, 0, undefined]);
  });

  it('finds the object a member chain starts from', () => {
    const root = memberRoot(expressionOf('first.second.third'));

    expect([root.type, root.range]).toEqual(['Identifier', [1, 6]]);
    expect(memberRoot(expressionOf('call()')).type).toBe('CallExpression');
  });
});

describe('every resolved part of a type', () => {
  const { checker, typeOf } = checkerFor(
    'declare function f<T>(open: T, text: string, either: string | number): void;',
  );
  const accepting = { split: () => undefined, accepts: () => true };
  const stringsOnly = {
    split: (type: TypeScript.Type) => (type.isUnion() ? type.types : undefined),
    accepts: (type: TypeScript.Type) => (type.flags & ts.TypeFlags.StringLike) !== 0,
  };

  it('rejects a type parameter whose constraint cannot be resolved', () => {
    expect(everyResolvedPart(checker, typeOf('open'), accepting)).toBe(false);
  });

  it('accepts the parts the check accepts and rejects the rest', () => {
    expect(everyResolvedPart(checker, typeOf('text'), accepting)).toBe(true);
    expect(everyResolvedPart(checker, typeOf('either'), accepting)).toBe(true);
    expect(everyResolvedPart(checker, typeOf('text'), stringsOnly)).toBe(true);
    expect(everyResolvedPart(checker, typeOf('either'), stringsOnly)).toBe(false);
  });
});
