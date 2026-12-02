import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { programOf } from '../../test-support/parser-program.mts';
import { compositeOperands, nameText, soleBodyValue, unwrapAwait } from '../typed/node-views.mts';

function isStringLiteral(node: TSESTree.Node): node is TSESTree.StringLiteral {
  return node.type === AST_NODE_TYPES.Literal && typeof node.value === 'string';
}

function statementOf(code: string): TSESTree.ProgramStatement {
  const [first] = programOf(code).body;
  if (first !== undefined) {
    return first;
  }
  throw new TypeError('The parser did not return a statement.');
}

function expressionOf(code: string): TSESTree.Expression {
  const statement = statementOf(code);
  if (statement.type !== AST_NODE_TYPES.ExpressionStatement) {
    throw new TypeError('Expected an expression statement.');
  }
  return statement.expression;
}

function functionOf(code: string): TSESTree.FunctionDeclaration {
  const statement = statementOf(code);
  if (statement.type !== AST_NODE_TYPES.FunctionDeclaration) {
    throw new TypeError('Expected a function declaration.');
  }
  return statement;
}

function arrowOf(code: string): TSESTree.ArrowFunctionExpression {
  const expression = expressionOf(code);
  if (expression.type !== AST_NODE_TYPES.ArrowFunctionExpression) {
    throw new TypeError('Expected an arrow function.');
  }
  return expression;
}

function identifierOf(code: string): TSESTree.Identifier {
  const expression = expressionOf(code);
  if (expression.type !== AST_NODE_TYPES.Identifier) {
    throw new TypeError('Expected an identifier.');
  }
  return expression;
}

function stringLiteralOf(code: string): TSESTree.StringLiteral {
  const expression = expressionOf(code);
  if (!isStringLiteral(expression)) {
    throw new TypeError('Expected a string literal.');
  }
  return expression;
}

describe('soleBodyValue', () => {
  it('returns an expression body as it is', () => {
    const arrow = arrowOf('(() => 1)');
    expect(soleBodyValue(arrow, 'ReturnStatement')).toBe(arrow.body);
  });

  it('returns the value of a single matching statement', () => {
    expect(soleBodyValue(functionOf('function f() { return 1; }'), 'ReturnStatement')?.type).toBe(
      AST_NODE_TYPES.Literal,
    );
    expect(soleBodyValue(functionOf('function f() { go(); }'), 'ExpressionStatement')?.type).toBe(
      AST_NODE_TYPES.CallExpression,
    );
  });

  it('returns nothing for other bodies', () => {
    expect(
      soleBodyValue(functionOf('function f() { return; }'), 'ReturnStatement'),
    ).toBeUndefined();
    expect(soleBodyValue(functionOf('function f() { go(); }'), 'ReturnStatement')).toBeUndefined();
    expect(
      soleBodyValue(functionOf('function f() { return 1; }'), 'ExpressionStatement'),
    ).toBeUndefined();
    expect(
      soleBodyValue(functionOf('function f() { if (a) { b(); } }'), 'ReturnStatement'),
    ).toBeUndefined();
    expect(soleBodyValue(functionOf('function f() {}'), 'ReturnStatement')).toBeUndefined();
    expect(
      soleBodyValue(functionOf('function f() { a(); b(); }'), 'ExpressionStatement'),
    ).toBeUndefined();
  });
});

const TEMPLATE_SOURCE = `\`\${a}-\${b}\``;

describe('compositeOperands', () => {
  it('lists template expressions and binary operands', () => {
    expect(compositeOperands(expressionOf(TEMPLATE_SOURCE))).toHaveLength(2);
    expect(compositeOperands(expressionOf('a + b'))).toHaveLength(2);
    expect(compositeOperands(expressionOf('a'))).toBeUndefined();
  });
});

describe('nameText', () => {
  it('reads identifier names and string literal values', () => {
    expect(nameText(identifierOf('name'))).toBe('name');
    expect(nameText(stringLiteralOf("'quoted'"))).toBe('quoted');
  });
});

describe('unwrapAwait', () => {
  it('unwraps an await and keeps anything else', () => {
    const awaited = expressionOf('await load()');
    expect(unwrapAwait(awaited)?.type).toBe(AST_NODE_TYPES.CallExpression);
    const plain = expressionOf('load()');
    expect(unwrapAwait(plain)).toBe(plain);
    expect(unwrapAwait(undefined)).toBeUndefined();
  });
});
