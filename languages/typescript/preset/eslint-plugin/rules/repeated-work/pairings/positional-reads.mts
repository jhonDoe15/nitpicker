import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { someNode } from '../../collections/costly-forms/repeated-runs.mts';
import { propertyName, type SourceCode } from '../../typed/node-views.mts';
import { contains, variableNamed } from '../../analysis/ancestry/ancestry.mts';
import { unwrapped } from '../../typed/syntax-views.mts';
import { isFixedTable } from './filtered-lists.mts';
import { startsEmpty } from './filled/empty-lists.mts';
import { isPlainPath, pathRoot } from '../support/plain-paths.mts';

type Counted = {
  readonly index: string;
  readonly bound: TSESTree.Node;
  readonly isFromStart: boolean;
};

function isOuterPartner(
  sourceCode: SourceCode,
  read: TSESTree.MemberExpression,
  area: TSESTree.Node,
): boolean {
  const root = pathRoot(read.object);
  const definition =
    root.type === AST_NODE_TYPES.Identifier ? variableNamed(sourceCode, root)?.defs[0] : undefined;
  const written =
    read.parent.type === AST_NODE_TYPES.AssignmentExpression && read.parent.left === read;
  return (
    !written &&
    (startsEmpty(sourceCode, read.object) || !isFixedTable(sourceCode, read.object)) &&
    (definition === undefined || !contains(area, definition.name))
  );
}

export function indexedLists(
  sourceCode: SourceCode,
  index: string,
  area: TSESTree.Node,
): TSESTree.Node[] {
  const found = new Map<string, TSESTree.Node>();
  someNode(area, (node) => {
    if (
      node.type === AST_NODE_TYPES.MemberExpression &&
      node.computed &&
      node.property.type === AST_NODE_TYPES.Identifier &&
      node.property.name === index &&
      isPlainPath(node.object) &&
      isOuterPartner(sourceCode, node, area)
    ) {
      found.set(sourceCode.getText(unwrapped(node.object)), node.object);
    }
    return false;
  });
  return [...found.values()];
}

function lengthOwner(node: TSESTree.Node): TSESTree.Node | undefined {
  return node.type === AST_NODE_TYPES.MemberExpression &&
    node.property.type === AST_NODE_TYPES.Identifier &&
    propertyName(node) === 'length'
    ? node.object
    : undefined;
}

function lengthBound(
  test: TSESTree.ForStatement['test'],
  index: string,
): TSESTree.Node | undefined {
  return test?.type === AST_NODE_TYPES.BinaryExpression &&
    test.operator === '<' &&
    test.left.type === AST_NODE_TYPES.Identifier &&
    test.left.name === index
    ? lengthOwner(test.right)
    : undefined;
}

function startsAtZero({ init }: TSESTree.VariableDeclarator): boolean {
  return init?.type === AST_NODE_TYPES.Literal && init.value === 0;
}

export function countedLoop({ init, test }: TSESTree.ForStatement): Counted | undefined {
  const [declarator] = init?.type === AST_NODE_TYPES.VariableDeclaration ? init.declarations : [];
  if (declarator?.id.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  const index = declarator.id.name;
  const bound = lengthBound(test, index);
  return bound && { index, bound, isFromStart: startsAtZero(declarator) };
}
