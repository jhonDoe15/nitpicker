import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { callsWithin } from '../effects/held-scopes.mts';
import { importedBindings } from '../security/imported-names.mts';
import { enclosingLoop } from '../loops/shapes/loop-shapes.mts';
import { outerCalls } from '../loops/builders/chain-execution.mts';
import type { Context } from '../security/security-values.mts';
import { chainOuterCall, describePath, ioEffect, ioKind } from '../support/io-effects.mts';
import { isListParent } from './list-parents.mts';
import type { Callback } from '../typed/syntax-views.mts';
import { resolverSite } from './resolver-sites.mts';

type Call = TSESTree.CallExpression | TSESTree.TaggedTemplateExpression;

const LOADER_WORDS = /loader|cache/iu;
const LOADER_METHODS = new Set(['load', 'loadMany']);

function segmentOf(node: TSESTree.Node): string {
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return node.computed ? '' : node.property.name;
  }
  return node.type === AST_NODE_TYPES.Identifier ? node.name : '';
}

function namesOf(call: Call): string[] {
  const names: string[] = [];
  const pending: TSESTree.Node[] = [
    call.type === AST_NODE_TYPES.CallExpression ? call.callee : call.tag,
  ];
  for (const current of pending) {
    if (current.type === AST_NODE_TYPES.CallExpression) {
      pending.push(current.callee);
      continue;
    }
    names.push(segmentOf(current));
    if (current.type === AST_NODE_TYPES.MemberExpression) {
      pending.push(current.object);
    }
  }
  return names;
}

const PRISMA_BATCHED = new Set(['findUnique', 'findUniqueOrThrow']);
const PRISMA_NAME = /prisma/iu;

function isPrismaBatched(call: Call, context: Context): boolean {
  const names = namesOf(call);
  const prisma =
    names.some((name) => PRISMA_NAME.test(name)) ||
    [...importedBindings(context.sourceCode.ast).values()].some(({ module }) =>
      module.endsWith('prisma/client'),
    );
  return prisma && names.some((name) => PRISMA_BATCHED.has(name));
}

function isBatched(call: Call): boolean {
  const [method = '', ...owners] = namesOf(call);
  return LOADER_METHODS.has(method) || owners.some((name) => LOADER_WORDS.test(name));
}

type Effect = NonNullable<ReturnType<typeof ioEffect>>;

function reportsInstead(outer: Call, call: Call, context: Context): boolean {
  return (
    ioKind(outer, context) === ioKind(call, context) &&
    (outer === chainOuterCall(call) || !isBatched(outer))
  );
}

function isPerParent(context: Context, call: Call, effect: Effect): boolean {
  return (
    effect.kind !== 'message' &&
    !isBatched(call) &&
    !isPrismaBatched(call, context) &&
    enclosingLoop(call, context) === undefined &&
    !outerCalls(call).some((outer) => reportsInstead(outer, call, context))
  );
}

function reportedCalls(context: Context, fn: Callback): { call: Call; effect: Effect }[] {
  return callsWithin(fn.body, context.sourceCode.visitorKeys).flatMap((call) => {
    const effect = ioEffect(call, context);
    return effect !== undefined && isPerParent(context, call, effect) ? [{ call, effect }] : [];
  });
}

export const rule: TSESLint.RuleModule<
  'perParent',
  [],
  { readonly requiresTypeChecking: boolean }
> = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Do not query the database or call a service once per parent in a GraphQL field resolver',
      requiresTypeChecking: true,
    },
    schema: [],
    messages: {
      perParent: [
        'This field resolver runs {{callee}} once per `{{parent}}` object, and `{{parent}}` is returned as a list:',
        'N parents cost N queries. Batch it with a DataLoader created per request (`loaders.owner.load(parent.ownerId)`),',
        'read data already on the parent, or read a request-scoped cache.',
        'An exception fits only when the list of `{{parent}}` objects is always tiny.',
      ].join(' '),
    },
  },
  create(context) {
    function check(node: TSESTree.MethodDefinition | TSESTree.Property): void {
      const site = resolverSite(context.sourceCode, node);
      if (site === undefined || !isListParent(site.parent, context)) {
        return;
      }
      for (const { call, effect } of reportedCalls(context, site.fn)) {
        context.report({
          node: call,
          messageId: 'perParent',
          data: { callee: describePath(effect.path), parent: site.parent },
        });
      }
    }
    return { MethodDefinition: check, Property: check };
  },
};
