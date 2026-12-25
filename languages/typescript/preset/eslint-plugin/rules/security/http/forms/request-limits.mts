import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { referencesOf } from '../../../analysis/constant-resolution.mts';
import { ancestorsOf, chainOf, depthFirst, nodeChildren } from '../../../typed/node-views.mts';
import { memberName, type Context } from '../../security-values.mts';
import { endsWithoutAnswer } from './request-ends.mts';

type FieldUses = Map<string | undefined, TSESTree.Node[]>;

const fieldsByOwner = new WeakMap<TSESTree.Node, FieldUses>();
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

function ownFields(owner: TSESTree.Node): FieldUses {
  const uses: FieldUses = new Map();
  for (const node of depthFirst<TSESTree.Node>(owner, nodeChildren)) {
    if (isOwnField(node)) {
      const name = memberName(node);
      uses
        .set(name, uses.get(name) ?? [])
        .get(name)
        ?.push(node);
    }
  }
  return uses;
}

function fieldUses(context: Context, field: TSESTree.MemberExpression): TSESTree.Node[] {
  const owner =
    ancestorsOf(field).find(({ type }) => type === AST_NODE_TYPES.ClassBody) ??
    context.sourceCode.ast;
  const uses = fieldsByOwner.get(owner) ?? ownFields(owner);
  fieldsByOwner.set(owner, uses);
  return uses.get(memberName(field)) ?? [];
}

function heldUses(context: Context, holder: TSESTree.Node | undefined): TSESTree.Node[] {
  if (holder?.type === AST_NODE_TYPES.Identifier) {
    return referencesOf(context, holder, holder.name).map(({ identifier }) => identifier);
  }
  return holder !== undefined && isOwnField(holder) ? fieldUses(context, holder) : [];
}

export function hasOtherLimit(context: Context, call: TSESTree.CallExpression): boolean {
  const chain = chainFrom(call);
  const holder = chain.map(holderOf).find((held) => held !== undefined);
  const uses = heldUses(context, holder).flatMap(chainFrom);
  return endsWithoutAnswer({ context, call, values: new Set([...chain, ...uses]) });
}
