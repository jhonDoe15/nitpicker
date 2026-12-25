import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { resolveConstant } from '../../../analysis/constant-resolution.mts';
import { lastOf } from '../../../../../../../../shared/lists/lists.mts';
import { importedBindings } from '../../../security/imported-names.mts';
import { unwrapped, type Context } from '../../../security/security-values.mts';
import { chainOf } from '../../../../../../../../shared/traversal.mts';
import { calledName, isClientModule } from '../built-clients.mts';
import { everyNode } from './read-names.mts';

const STATUS_NAME = /status|code/iu;
const DESCRIBING = /^(?:.*mess(?:age)?|.*msg|.*text|name|.*code|str|string)$/iu;
const READING_CALLS = new Set([
  'Number',
  'String',
  'parseInt',
  'stringify',
  'toLowerCase',
  'toString',
  'toUpperCase',
  'trim',
]);

function readNodes(context: Context, node: TSESTree.Node): TSESTree.Node[] {
  return [node, resolveConstant(context, unwrapped(node))].flatMap((root) =>
    everyNode(context, root),
  );
}

function isReadAsIs(nodes: readonly TSESTree.Node[]): boolean {
  return nodes.every(
    (node) =>
      (node.type !== AST_NODE_TYPES.CallExpression || READING_CALLS.has(calledName(node))) &&
      (node.type !== AST_NODE_TYPES.BinaryExpression || node.operator === 'instanceof') &&
      !(node.type === AST_NODE_TYPES.Identifier && node.name === 'constructor'),
  );
}

export function isStatus(context: Context, node: TSESTree.Node): boolean {
  const nodes = readNodes(context, node);
  return (
    isReadAsIs(nodes) &&
    nodes.some((each) => each.type === AST_NODE_TYPES.Identifier && STATUS_NAME.test(each.name))
  );
}

export function describesFailure(context: Context, node: TSESTree.Node): boolean {
  const nodes = readNodes(context, node);
  return (
    isReadAsIs(nodes) &&
    nodes.some(
      (each) =>
        (each.type === AST_NODE_TYPES.Identifier && DESCRIBING.test(each.name)) ||
        each.type === AST_NODE_TYPES.TemplateLiteral,
    )
  );
}

export function isClientError(context: Context, node: TSESTree.Node): boolean {
  const start = unwrapped(node);
  const chain = chainOf<TSESTree.Node>(start, (link) =>
    link.type === AST_NODE_TYPES.MemberExpression ? unwrapped(link.object) : undefined,
  );
  const root = lastOf(chain, start);
  const binding =
    root.type === AST_NODE_TYPES.Identifier
      ? importedBindings(context.sourceCode.ast).get(root.name)
      : undefined;
  return binding !== undefined && isClientModule(binding.module);
}
