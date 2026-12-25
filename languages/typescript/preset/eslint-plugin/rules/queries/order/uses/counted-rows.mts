import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../../shared/lists/lists.mts';
import {
  referencesOf,
  isFunctionNode,
  stringValue,
} from '../../../analysis/constant-resolution.mts';
import {
  memberName,
  staticKey,
  unwrapped,
  type Context,
} from '../../../security/security-values.mts';
import { chainSteps, nextStep, outermostCall } from '../../query-chains.mts';
import { outerOf } from '../../result-uses.mts';
import {
  choiceOf,
  isLengthAssertion,
  isPresenceTest,
  parallelPattern,
  runnerCall,
  thenCall,
} from './sites/value-sites.mts';

const QUERY = 'query';
const ROWS = 'rows';
const ROW = 'row';

type Mode = typeof QUERY | typeof ROWS | typeof ROW;
type Held = { readonly node: TSESTree.Node; readonly mode: Mode; readonly result: Mode };
type Uses = readonly Held[] | undefined;
type MaybeNode = TSESTree.Node | undefined;

const COUNTS = new Set<string | undefined>(['length', 'rowCount']);
const SINGLE_ROW_STEPS = new Set<string | undefined>([
  'executeTakeFirst',
  'executeTakeFirstOrThrow',
  'getOne',
  'getOneOrFail',
  'getRawOne',
  'first',
  'get',
]);
const SYNCHRONOUS_STEPS = new Set<string | undefined>(['all', 'get']);
const SELECT = /\b(?:select|SELECT)\b/u;
const OFFSET = /\b(?:offset|OFFSET)\b/u;
const PAIR_STEP = /AndCount(?:All)?$/u;

function identifierUses(context: Context, identifier: TSESTree.Identifier, held: Held): Uses {
  const later = referencesOf(context, identifier, identifier.name).filter(
    (reference) => reference.init !== true,
  );
  return later.length === 0 || later.some((reference) => reference.isWrite())
    ? undefined
    : later.map((reference) => ({ ...held, node: reference.identifier }));
}

function joined(parts: readonly Uses[]): Uses {
  const known = parts.filter((part) => part !== undefined);
  return known.length === parts.length && parts.length > 0 ? known.flat() : undefined;
}

function firstRowUses(context: Context, pattern: TSESTree.ArrayPattern, held: Held): Uses {
  const elements = pattern.elements.filter((element) => element !== null);
  return joined(
    elements.map((element) =>
      element.type === AST_NODE_TYPES.Identifier
        ? identifierUses(context, element, { ...held, mode: ROW })
        : undefined,
    ),
  );
}

function fieldUses(context: Context, pattern: TSESTree.ObjectPattern, held: Held): Uses {
  return joined(
    pattern.properties.map((property) => {
      const key = staticKey(property);
      if (COUNTS.has(key)) {
        return [];
      }
      return key === ROWS && property.value?.type === AST_NODE_TYPES.Identifier
        ? identifierUses(context, property.value, held)
        : undefined;
    }),
  );
}

function patternUses(context: Context, pattern: MaybeNode, held: Held): Uses {
  if (pattern?.type === AST_NODE_TYPES.Identifier) {
    return identifierUses(context, pattern, held);
  }
  if (held.mode !== ROWS) {
    return undefined;
  }
  if (pattern?.type === AST_NODE_TYPES.ArrayPattern) {
    return firstRowUses(context, pattern, held);
  }
  return pattern?.type === AST_NODE_TYPES.ObjectPattern
    ? fieldUses(context, pattern, held)
    : undefined;
}

function callbackUses(context: Context, callback: MaybeNode, result: Mode): Uses {
  return isFunctionNode(callback)
    ? patternUses(context, callback.params[0], { node: callback, mode: result, result })
    : undefined;
}

function heldBy(call: TSESTree.CallExpression, last: string): Held {
  const result = SINGLE_ROW_STEPS.has(last) ? ROW : ROWS;
  return { node: call, mode: SYNCHRONOUS_STEPS.has(last) ? result : QUERY, result };
}

function queryUses(context: Context, call: TSESTree.CallExpression): Uses {
  const { steps } = chainSteps(call);
  const then = steps.findIndex((step) => step.name === 'then');
  const last = steps.at(then === -1 ? -1 : then - 1)?.name;
  if (last === undefined || PAIR_STEP.test(last)) {
    return undefined;
  }
  const held = heldBy(call, last);
  return then === -1 ? [held] : callbackUses(context, steps[then]?.call.arguments[0], held.result);
}

function pendingUses(context: Context, held: Held): Uses {
  const site = outerOf(held.node);
  const run = runnerCall(site);
  if (run !== undefined) {
    return [{ node: run, mode: ROWS, result: ROWS }];
  }
  const call = nextStep(site);
  return call === undefined
    ? patternUses(context, parallelPattern(site), { ...held, mode: held.result })
    : queryUses(context, outermostCall(call));
}

function isWritten(member: TSESTree.Node): boolean {
  const { parent } = member;
  return (
    parent?.type === AST_NODE_TYPES.UpdateExpression ||
    (parent?.type === AST_NODE_TYPES.AssignmentExpression && parent.left === member)
  );
}

function elementOf(
  member: TSESTree.MemberExpression,
  name: string | undefined,
): TSESTree.Node | undefined {
  if (name === 'at') {
    return nextStep(member.object);
  }
  return member.computed && stringValue(member.property) === undefined ? member : undefined;
}

function memberUses(member: TSESTree.MemberExpression, held: Held): Uses {
  const name = memberName(member);
  if (COUNTS.has(name)) {
    return isWritten(member) ? undefined : [];
  }
  if (name === ROWS) {
    return [{ ...held, node: member }];
  }
  const element = elementOf(member, name);
  return element && [{ ...held, node: element, mode: ROW }];
}

function passedOn(site: TSESTree.Node, held: Held): Held | undefined {
  const choice = choiceOf(site);
  if (choice !== undefined) {
    return { ...held, node: choice };
  }
  const call = held.mode === QUERY ? undefined : thenCall(site);
  return call && { node: call, mode: QUERY, result: held.mode };
}

function rowsUses(site: TSESTree.Node, held: Held): Uses {
  const { parent } = site;
  return held.mode === ROWS &&
    parent?.type === AST_NODE_TYPES.MemberExpression &&
    parent.object === site
    ? memberUses(parent, held)
    : undefined;
}

function valueUses(context: Context, site: TSESTree.Node, held: Held): Uses {
  const isRead = isPresenceTest(site) || (held.mode === ROWS && isLengthAssertion(site));
  if (held.mode !== QUERY && isRead) {
    return [];
  }
  const passed = passedOn(site, held);
  if (passed !== undefined) {
    return [passed];
  }
  return held.mode === QUERY ? pendingUses(context, held) : rowsUses(site, held);
}

function heldUses(context: Context, held: Held): Uses {
  const site = outerOf(held.node);
  const { parent } = site;
  if (parent?.type === AST_NODE_TYPES.VariableDeclarator && parent.init === site) {
    return patternUses(context, parent.id, held);
  }
  if (parent?.type === AST_NODE_TYPES.AwaitExpression) {
    return [{ ...held, node: parent, mode: held.result }];
  }
  return valueUses(context, site, held);
}

function allCounted(context: Context, start: Uses): boolean {
  const pending = [...(start ?? [])];
  for (const held of pending) {
    const uses = heldUses(context, held);
    if (uses === undefined) {
      return false;
    }
    appendAll(pending, uses);
  }
  return start !== undefined;
}

export function onlyCounted(context: Context, query: TSESTree.CallExpression): boolean {
  return allCounted(context, queryUses(context, outermostCall(query)));
}

function runningCall(text: TSESTree.Node): TSESTree.CallExpression | undefined {
  const { parent } = outerOf(text);
  return parent?.type === AST_NODE_TYPES.CallExpression && unwrapped(parent.arguments[0]) === text
    ? parent
    : nextStep(text);
}

export function onlyCountedText(context: Context, text: TSESTree.Node): boolean {
  const call = runningCall(text);
  const source = context.sourceCode.getText(text);
  const isSingleSelect = source.split(SELECT).length === 2 && !OFFSET.test(source);
  const start =
    call === undefined
      ? [{ node: text, mode: QUERY, result: ROWS } as const]
      : queryUses(context, outermostCall(call));
  return isSingleSelect && allCounted(context, start);
}
