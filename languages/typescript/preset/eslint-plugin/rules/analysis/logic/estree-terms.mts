import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { lastOf } from '../../../../../../../shared/lists/lists.mts';
import type { SourceCode } from '../../typed/node-views.mts';
import type { Term } from '../../../../../../../shared/logic/typed/term-types.mts';
import { foldTree } from '../../../../../../../shared/traversal.mts';
import { term, withRange } from '../../../../../../../shared/logic/terms.mts';

export type { Term } from '../../../../../../../shared/logic/typed/term-types.mts';

type Transparent =
  | TSESTree.TSAsExpression
  | TSESTree.TSNonNullExpression
  | TSESTree.TSSatisfiesExpression
  | TSESTree.TSTypeAssertion
  | TSESTree.TSInstantiationExpression;

type Operator = TSESTree.UnaryExpression | TSESTree.BinaryExpression | TSESTree.LogicalExpression;
type Composite =
  Operator | TSESTree.ConditionalExpression | TSESTree.MemberExpression | TSESTree.CallExpression;

const OPAQUE = 'opaque';
const LOOSE = new Set<string>([
  AST_NODE_TYPES.SequenceExpression,
  AST_NODE_TYPES.AssignmentExpression,
  AST_NODE_TYPES.YieldExpression,
]);

const OPERATORS = {
  [AST_NODE_TYPES.UnaryExpression]: 'unary',
  [AST_NODE_TYPES.BinaryExpression]: 'binary',
  [AST_NODE_TYPES.LogicalExpression]: 'logical',
} as const;

const COMPOSITES = new Set<string>([
  AST_NODE_TYPES.UnaryExpression,
  AST_NODE_TYPES.BinaryExpression,
  AST_NODE_TYPES.LogicalExpression,
  AST_NODE_TYPES.ConditionalExpression,
  AST_NODE_TYPES.MemberExpression,
  AST_NODE_TYPES.CallExpression,
]);

function isTransparent(node: TSESTree.Node): node is Transparent {
  return (
    node.type === AST_NODE_TYPES.TSAsExpression ||
    node.type === AST_NODE_TYPES.TSNonNullExpression ||
    node.type === AST_NODE_TYPES.TSSatisfiesExpression ||
    node.type === AST_NODE_TYPES.TSTypeAssertion ||
    node.type === AST_NODE_TYPES.TSInstantiationExpression
  );
}

function isCompositeType(node: TSESTree.Node): node is Composite {
  return COMPOSITES.has(node.type);
}

function isModeledMember(node: TSESTree.MemberExpression): boolean {
  return !node.optional && node.object.type !== AST_NODE_TYPES.Super;
}

function isModeled(node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.UnaryExpression) {
    return node.operator !== 'delete';
  }
  if (node.type === AST_NODE_TYPES.BinaryExpression) {
    return node.left.type !== AST_NODE_TYPES.PrivateIdentifier;
  }
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return isModeledMember(node);
  }
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return !node.optional && node.callee.type !== AST_NODE_TYPES.Super;
  }
  if (node.type === AST_NODE_TYPES.TemplateLiteral) {
    return node.expressions.length === 0;
  }
  if (node.type === AST_NODE_TYPES.Literal) {
    return !('regex' in node);
  }
  return true;
}

function compositeOf(node: TSESTree.Node): Composite | undefined {
  return isCompositeType(node) && isModeled(node) ? node : undefined;
}

function fieldsOf(node: Composite): readonly TSESTree.Node[] {
  switch (node.type) {
    case AST_NODE_TYPES.UnaryExpression: {
      return [node.argument];
    }
    case AST_NODE_TYPES.BinaryExpression:
    case AST_NODE_TYPES.LogicalExpression: {
      return [node.left, node.right];
    }
    case AST_NODE_TYPES.ConditionalExpression: {
      return [node.test, node.consequent, node.alternate];
    }
    case AST_NODE_TYPES.MemberExpression: {
      return node.computed ? [node.object, node.property] : [node.object];
    }
    case AST_NODE_TYPES.CallExpression: {
      return [node.callee, ...node.arguments];
    }
  }
}

function parts(node: TSESTree.Node): TSESTree.Node[] {
  if (isTransparent(node)) {
    return [node.expression];
  }
  const composite = compositeOf(node);
  return composite === undefined ? [] : [...fieldsOf(composite)];
}

function literalValue(node: TSESTree.Literal): string {
  if (typeof node.value === 'string') {
    return JSON.stringify(node.value);
  }
  if (typeof node.value === 'number') {
    return String(node.value);
  }
  if ('bigint' in node && typeof node.bigint === 'string') {
    return `${BigInt(node.bigint).toString()}n`;
  }
  const isNull = node.value === null && !('regex' in node) && !('bigint' in node);
  return isNull ? 'null' : node.raw;
}

function leaf(node: TSESTree.Node, sourceCode: Pick<SourceCode, 'getText'>): Term {
  if (!isModeled(node)) {
    return opaque(node, sourceCode.getText(node));
  }
  if (node.type === AST_NODE_TYPES.Literal) {
    return term('literal', literalValue(node));
  }
  if (node.type === AST_NODE_TYPES.TemplateLiteral) {
    return term('literal', JSON.stringify(node.quasis.map((quasi) => quasi.value.cooked).join('')));
  }
  if (node.type === AST_NODE_TYPES.Identifier) {
    return term('name', node.name);
  }
  if (node.type === AST_NODE_TYPES.ThisExpression) {
    return term('this');
  }
  return opaque(node, sourceCode.getText(node));
}

function opaque(node: TSESTree.Node, text: string): Term {
  if (node.type === AST_NODE_TYPES.ArrowFunctionExpression) {
    return { ...term(OPAQUE, text), loose: true, assignment: true };
  }
  return LOOSE.has(node.type) ? { ...term(OPAQUE, text), loose: true } : term(OPAQUE, text);
}

function isOperator(node: Composite): node is Operator {
  return (
    node.type === AST_NODE_TYPES.UnaryExpression ||
    node.type === AST_NODE_TYPES.BinaryExpression ||
    node.type === AST_NODE_TYPES.LogicalExpression
  );
}

function memberTerm(node: TSESTree.MemberExpression, children: Term[]): Term {
  if (node.computed) {
    return term('index', undefined, children);
  }
  const name =
    node.property.type === AST_NODE_TYPES.PrivateIdentifier
      ? `#${node.property.name}`
      : node.property.name;
  return term('member', name, children);
}

function composite(node: Composite, children: Term[]): Term {
  if (isOperator(node)) {
    return term(OPERATORS[node.type], node.operator, children);
  }
  switch (node.type) {
    case AST_NODE_TYPES.ConditionalExpression: {
      return term('conditional', undefined, children);
    }
    case AST_NODE_TYPES.MemberExpression: {
      return memberTerm(node, children);
    }
    case AST_NODE_TYPES.CallExpression: {
      return term('call', undefined, children);
    }
  }
}

type SourceText = Pick<SourceCode, 'getText'>;

function made(node: TSESTree.Node, children: Term[], sourceCode: SourceText): Term {
  if (isTransparent(node)) {
    return lastOf(children, term(OPAQUE));
  }
  const modeled = compositeOf(node);
  const shape = modeled === undefined ? leaf(node, sourceCode) : composite(modeled, children);
  return withRange(shape, node.range);
}

/** The term of an expression. */
export function toTerm(root: TSESTree.Node, sourceCode: SourceText): Term {
  return foldTree<TSESTree.Node, undefined, Term>(root, undefined, {
    expand: (node) => parts(node).map((child) => [child, undefined]),
    combine: (node, _context, children) => made(node, children, sourceCode),
  });
}
