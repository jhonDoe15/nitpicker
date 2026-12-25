import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { someNode } from '../../collections/costly-forms/repeated-runs.mts';
import type { SourceCode } from '../../typed/node-views.mts';
import { ancestorsOf, variableNamed } from '../../analysis/ancestry/ancestry.mts';
import { unwrapped, type FunctionNode } from '../../typed/syntax-views.mts';

type MessageId = 'pairPerCell';

const LOOPS = new Set<string>([
  AST_NODE_TYPES.ForOfStatement,
  AST_NODE_TYPES.ForInStatement,
  AST_NODE_TYPES.ForStatement,
  AST_NODE_TYPES.WhileStatement,
  AST_NODE_TYPES.DoWhileStatement,
]);

function isLoop(node: TSESTree.Node): boolean {
  return LOOPS.has(node.type);
}

function loopDepth(node: TSESTree.Node, boundary: TSESTree.Node): number {
  let depth = 0;
  for (const at of ancestorsOf(node)) {
    if (at === boundary) {
      return depth;
    }
    depth += isLoop(at) ? 1 : 0;
  }
  return depth;
}

function builtPair(generator: FunctionNode): TSESTree.Node | undefined {
  let found: TSESTree.Node | undefined;
  someNode(generator.body, (node) => {
    if (
      node.type === AST_NODE_TYPES.YieldExpression &&
      !node.delegate &&
      node.argument !== null &&
      [AST_NODE_TYPES.ArrayExpression, AST_NODE_TYPES.ObjectExpression].includes(
        unwrapped(node.argument).type,
      ) &&
      loopDepth(node, generator) >= 2
    ) {
      found = node.argument;
    }
    return found !== undefined;
  });
  return found;
}

function definedValue(node: TSESLint.Scope.Definition['node']): TSESTree.Node | undefined {
  return node.type === AST_NODE_TYPES.VariableDeclarator ? (node.init ?? undefined) : node;
}

function singleDefinitionNode(
  sourceCode: SourceCode,
  call: TSESTree.Node,
): TSESTree.Node | undefined {
  if (
    call.type !== AST_NODE_TYPES.CallExpression ||
    call.callee.type !== AST_NODE_TYPES.Identifier
  ) {
    return undefined;
  }
  const [definition, ...others] = variableNamed(sourceCode, call.callee)?.defs ?? [];
  if (definition === undefined || others.length > 0) {
    return undefined;
  }
  return definedValue(definition.node);
}

function generatorOf(sourceCode: SourceCode, call: TSESTree.Node): FunctionNode | undefined {
  const node = singleDefinitionNode(sourceCode, call);
  return node?.type === AST_NODE_TYPES.FunctionDeclaration ||
    node?.type === AST_NODE_TYPES.FunctionExpression
    ? node
    : undefined;
}

function destructuredNames(left: TSESTree.ForOfStatement['left']): string[] {
  if (left.type !== AST_NODE_TYPES.VariableDeclaration) {
    return [];
  }
  const [declarator] = left.declarations;
  const pattern = declarator.id;
  if (
    pattern.type !== AST_NODE_TYPES.ArrayPattern &&
    pattern.type !== AST_NODE_TYPES.ObjectPattern
  ) {
    return [];
  }
  const names: string[] = [];
  someNode(pattern, (node) => {
    if (node.type === AST_NODE_TYPES.Identifier) {
      names.push(node.name);
    }
    return false;
  });
  return names;
}

function indexesWith(body: TSESTree.Node, names: readonly string[]): boolean {
  return someNode(
    body,
    (node) =>
      node.type === AST_NODE_TYPES.MemberExpression &&
      node.computed &&
      someNode(
        node.property,
        (part) => part.type === AST_NODE_TYPES.Identifier && names.includes(part.name),
      ),
  );
}

function exitsEarly(body: TSESTree.Node): boolean {
  return someNode(
    body,
    (node) =>
      node.type === AST_NODE_TYPES.BreakStatement || node.type === AST_NODE_TYPES.ReturnStatement,
  );
}

export const rule: TSESLint.RuleModule<MessageId> = {
  meta: {
    type: 'suggestion',
    docs: {
      description:
        'Disallow a generator that builds a new array or object for every cell of a nested loop to drive a table fill or scan',
    },
    schema: [],
    messages: {
      pairPerCell:
        'This generator builds a new `{{pair}}` for every cell of a nested loop. Loop over the two lists directly.',
    },
  },
  create(context) {
    const { sourceCode } = context;
    return {
      ForOfStatement(node) {
        const generator = generatorOf(sourceCode, node.right);
        const pair = generator?.generator === true ? builtPair(generator) : undefined;
        if (pair === undefined) {
          return;
        }
        const names = destructuredNames(node.left);
        if (names.length === 0 || !indexesWith(node.body, names) || exitsEarly(node.body)) {
          return;
        }
        context.report({
          node: node.right,
          messageId: 'pairPerCell',
          data: { pair: pair.type === AST_NODE_TYPES.ArrayExpression ? '[a, b]' : '{ a, b }' },
        });
      },
    };
  },
};
