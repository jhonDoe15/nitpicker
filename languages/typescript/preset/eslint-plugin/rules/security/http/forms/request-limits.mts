import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { referencesOf } from '../../../analysis/constant-resolution.mts';
import { nodeChildren } from '../../../typed/node-views.mts';
import { ancestorsOf } from '../../../analysis/ancestry/ancestry.mts';
import { chainOf, depthFirst } from '../../../../../../../../shared/traversal.mts';
import { memberName, type Context } from '../../security-values.mts';
import { endsWithoutAnswer } from './request-ends.mts';

export type OwnFields = (owner: TSESTree.Node) => readonly TSESTree.MemberExpression[];
type FieldScope = { readonly context: Context; readonly ownFields: OwnFields };

const CHAINED_LISTENERS = new Set<string | undefined>([
  'on',
  'once',
  'prependListener',
  'setHeader',
  'setNoDelay',
]);

function chainedListener(request: TSESTree.Node): TSESTree.CallExpression | undefined {
  const owner = request.parent;
  return owner?.type === AST_NODE_TYPES.MemberExpression &&
    owner.object === request &&
    CHAINED_LISTENERS.has(memberName(owner)) &&
    owner.parent.type === AST_NODE_TYPES.CallExpression &&
    owner.parent.callee === owner
    ? owner.parent
    : undefined;
}

function chainFrom(request: TSESTree.Node): TSESTree.Node[] {
  return chainOf<TSESTree.Node>(request, chainedListener);
}

function holderOf(request: TSESTree.Node): TSESTree.Node | undefined {
  const { parent } = request;
  if (parent?.type === AST_NODE_TYPES.VariableDeclarator) {
    return parent.id;
  }
  return parent?.type === AST_NODE_TYPES.AssignmentExpression ? parent.left : undefined;
}

function isOwnField(node: TSESTree.Node): node is TSESTree.MemberExpression {
  return (
    node.type === AST_NODE_TYPES.MemberExpression &&
    node.object.type === AST_NODE_TYPES.ThisExpression
  );
}

export function ownFieldsReader(): OwnFields {
  const known = new Map<TSESTree.Node, TSESTree.MemberExpression[]>();
  return (owner) => {
    const fields =
      known.get(owner) ?? [...depthFirst<TSESTree.Node>(owner, nodeChildren)].filter(isOwnField);
    known.set(owner, fields);
    return fields;
  };
}

function fieldUses(
  { context, ownFields }: FieldScope,
  field: TSESTree.MemberExpression,
): TSESTree.Node[] {
  const name = memberName(field);
  const owner =
    ancestorsOf(field).find(({ type }) => type === AST_NODE_TYPES.ClassBody) ??
    context.sourceCode.ast;
  return ownFields(owner).filter((node) => memberName(node) === name);
}

function heldUses(scope: FieldScope, holder: TSESTree.Node | undefined): TSESTree.Node[] {
  if (holder?.type === AST_NODE_TYPES.Identifier) {
    return referencesOf(scope.context, holder, holder.name).map(({ identifier }) => identifier);
  }
  return holder !== undefined && isOwnField(holder) ? fieldUses(scope, holder) : [];
}

export function hasOtherLimit(scope: FieldScope, call: TSESTree.CallExpression): boolean {
  const chain = chainFrom(call);
  const holder = chain.map(holderOf).find((held) => held !== undefined);
  const uses = heldUses(scope, holder).flatMap(chainFrom);
  return endsWithoutAnswer({ context: scope.context, call, values: new Set([...chain, ...uses]) });
}
