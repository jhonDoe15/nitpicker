import {
  AST_NODE_TYPES,
  type ParserServicesWithTypeInformation,
  type TSESLint,
  type TSESTree,
} from '@typescript-eslint/utils';
import { findVariable } from '../analysis/constant-resolution.mts';
import {
  enclosingLoop,
  isIterationCall,
  type EnclosingLoop,
} from '../loops/shapes/loop-shapes.mts';
import { leavesItsLoops } from '../loops/shapes/leaving-calls.mts';
import { typeServices, type Context } from '../security/security-values.mts';
import { nameOf } from '../typed/node-views.mts';
import { contains } from '../analysis/ancestry/ancestry.mts';
import { ASSERTION_WRAPPERS, unwrapOf } from '../typed/syntax-views.mts';
import {
  helperRelation,
  isFetched,
  lazyBinding,
  lazyRelation,
  originQuery,
  type QueryOrigin,
} from './lazy-relations.mts';
import type { Relation } from './relations/typeorm-schema.mts';
import { suggestible } from '../../fixes/support/descriptors.mts';
import { lazyRelationFix } from '../../fixes/queries/relations/lazy-relation-fix.mts';

type Services = ParserServicesWithTypeInformation;
type LoopItem = {
  readonly declared: TSESTree.Node | undefined;
  readonly iterable: TSESTree.Node;
  readonly loop: TSESTree.Node;
};
type Found = { readonly item: LoopItem; readonly relation: Relation };
type Finding = Relation & { readonly origin: string; readonly query: QueryOrigin };

const THEN_STEPS = new Set(['then', 'catch', 'finally']);

function forOfItem(loop: TSESTree.ForOfStatement): LoopItem {
  const { left, right } = loop;
  const declared =
    left.type === AST_NODE_TYPES.VariableDeclaration ? left.declarations[0].id : left;
  return { declared, iterable: right, loop };
}

function callbackItem(callback: EnclosingLoop['callback']): LoopItem | undefined {
  const call = callback?.parent;
  return callback !== undefined &&
    call?.type === AST_NODE_TYPES.CallExpression &&
    call.callee.type === AST_NODE_TYPES.MemberExpression
    ? { declared: callback.params[0], iterable: call.callee.object, loop: callback }
    : undefined;
}

function loopItem(found: EnclosingLoop): LoopItem | undefined {
  return found.loop?.type === AST_NODE_TYPES.ForOfStatement
    ? forOfItem(found.loop)
    : callbackItem(found.callback);
}

function holdsItem(variable: TSESLint.Scope.Variable, { declared, loop }: LoopItem): boolean {
  if (declared === undefined || variable.defs[0]?.name === declared) {
    return declared !== undefined;
  }
  const writes = variable.references.filter(
    (reference) => reference.isWrite() && contains(loop, reference.identifier),
  );
  return writes.length === 1 && writes[0]?.identifier === declared;
}

function iteratedItem(context: Context, value: TSESTree.Node): LoopItem | undefined {
  const identifier = unwrapOf(value, ASSERTION_WRAPPERS);
  if (identifier.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  const found = enclosingLoop(identifier, context);
  const item = found === undefined ? undefined : loopItem(found);
  const variable = findVariable(context, identifier, identifier.name);
  if (item === undefined || variable === undefined || !holdsItem(variable, item)) {
    return undefined;
  }
  return leavesItsLoops(identifier, context) ? undefined : item;
}

function passedItem(
  context: Context,
  call: TSESTree.CallExpression,
):
  | { readonly item: LoopItem; readonly reference: TSESTree.Node; readonly index: number }
  | undefined {
  const [reference] = call.arguments;
  if (
    isIterationCall(call) &&
    call.callee.type === AST_NODE_TYPES.MemberExpression &&
    (reference?.type === AST_NODE_TYPES.Identifier ||
      reference?.type === AST_NODE_TYPES.MemberExpression)
  ) {
    return {
      item: { declared: undefined, iterable: call.callee.object, loop: call },
      reference,
      index: 0,
    };
  }
  const items = call.arguments.map((argument) => iteratedItem(context, argument));
  const index = items.findIndex((item) => item !== undefined);
  const item = items[index];
  return item === undefined ? undefined : { item, reference: call.callee, index };
}

function destructuredName(declarator: TSESTree.Node, binding: TSESTree.Node) {
  if (
    declarator.type !== AST_NODE_TYPES.VariableDeclarator ||
    declarator.id.type !== AST_NODE_TYPES.ObjectPattern ||
    declarator.init === null
  ) {
    return undefined;
  }
  const property = declarator.id.properties.find(
    (each): each is TSESTree.Property =>
      each.type === AST_NODE_TYPES.Property && !each.computed && each.value === binding,
  );
  const name = property === undefined ? undefined : nameOf(property.key);
  return name === undefined ? undefined : { name, source: declarator.init };
}

function destructuredRelation(
  context: Context,
  services: Services,
  identifier: TSESTree.Identifier,
): Found | undefined {
  const definition = findVariable(context, identifier, identifier.name)?.defs[0];
  const found = definition && destructuredName(definition.node, definition.name);
  if (found === undefined) {
    return undefined;
  }
  const item = iteratedItem(context, found.source);
  const relation = item && lazyBinding(services, found.source, found.name);
  return item === undefined || relation === undefined ? undefined : { item, relation };
}

function accessedRelation(
  context: Context,
  services: Services,
  member: TSESTree.Node,
): Found | undefined {
  const item =
    member.type === AST_NODE_TYPES.MemberExpression && !member.computed
      ? iteratedItem(context, member.object)
      : undefined;
  const relation = item === undefined ? undefined : lazyRelation(services, member);
  if (item !== undefined && relation !== undefined) {
    return { item, relation };
  }
  return member.type === AST_NODE_TYPES.Identifier
    ? destructuredRelation(context, services, member)
    : undefined;
}

function relationFinding(
  context: Context,
  services: Services,
  member: TSESTree.Node,
): Finding | undefined {
  const found = accessedRelation(context, services, member);
  if (found === undefined) {
    return undefined;
  }
  const origin = originQuery(context, services, found.item);
  return origin !== undefined && !isFetched(origin, found.relation.relation)
    ? { ...found.relation, origin: origin.label, query: origin }
    : undefined;
}

function thenedAccess(call: TSESTree.CallExpression): TSESTree.Node | undefined {
  const { callee } = call;
  return callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    THEN_STEPS.has(String(nameOf(callee.property)))
    ? callee.object
    : undefined;
}

function helperFinding(
  context: Context,
  services: Services,
  call: TSESTree.CallExpression,
): (Finding & { readonly access: string; readonly helper: string }) | undefined {
  const passed = passedItem(context, call);
  const origin = passed === undefined ? undefined : originQuery(context, services, passed.item);
  const relation =
    passed === undefined || origin === undefined
      ? undefined
      : helperRelation(services, passed.reference, passed.index);
  return passed !== undefined &&
    origin !== undefined &&
    relation !== undefined &&
    !isFetched(origin, relation.relation)
    ? {
        ...relation,
        origin: origin.label,
        query: origin,
        helper: context.sourceCode.getText(passed.reference),
      }
    : undefined;
}

function reportLazy(
  context: Context,
  {
    node,
    messageId,
    finding,
  }: {
    readonly node: TSESTree.Node;
    readonly messageId: 'lazy' | 'lazyHelper';
    readonly finding: Finding;
  },
): void {
  context.report(
    suggestible(
      { node, messageId, data: finding },
      {
        messageId: 'addRelation',
        plan: lazyRelationFix(context, finding.query, finding),
        data: finding,
      },
    ),
  );
}

export const rule: TSESLint.RuleModule<
  'lazy' | 'lazyHelper' | 'addRelation',
  [],
  { readonly requiresTypeChecking: boolean }
> = {
  meta: {
    type: 'problem',
    hasSuggestions: true,
    docs: {
      description: 'Do not load a lazy relation once per item of a query result',
      requiresTypeChecking: true,
    },
    schema: [],
    messages: {
      lazy: [
        '`{{entity}}.{{relation}}` is a lazy relation: awaiting it for each item loaded by `{{origin}}`',
        'runs one more query per item. Fetch it in that query: name it in `relations`',
        '(`relations: { {{relation}}: true }`) or join it with `leftJoinAndSelect`.',
        'An exception fits only when the loop reads it for a few items at most.',
      ].join(' '),
      lazyHelper: [
        '`{{helper}}` receives each item loaded by `{{origin}}` and awaits `{{access}}`,',
        'the lazy relation `{{entity}}.{{relation}}`: one more query per item. Fetch it in that query:',
        'name it in `relations` (`relations: { {{relation}}: true }`) or join it with `leftJoinAndSelect`.',
        'An exception fits only when the loop passes a few items at most.',
      ].join(' '),
      addRelation: 'Load `{{relation}}` in the query that loads the items, with `relations`.',
    },
  },
  create(context) {
    const services = typeServices(context);
    if (services === undefined) {
      return {};
    }
    return {
      CallExpression(node) {
        const finding = helperFinding(context, services, node);
        if (finding !== undefined) {
          reportLazy(context, { node, messageId: 'lazyHelper', finding });
        }
        const access = thenedAccess(node);
        const thened =
          access === undefined ? undefined : relationFinding(context, services, access);
        if (thened !== undefined && access?.type === AST_NODE_TYPES.MemberExpression) {
          reportLazy(context, { node, messageId: 'lazy', finding: thened });
        }
      },
      AwaitExpression(node) {
        const finding = relationFinding(context, services, node.argument);
        if (finding !== undefined) {
          reportLazy(context, { node, messageId: 'lazy', finding });
        }
      },
    };
  },
};
