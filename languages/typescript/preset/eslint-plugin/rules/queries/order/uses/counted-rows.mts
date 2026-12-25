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
import { chainSteps, nextStep, outermostCall, type Step } from '../../query-chains.mts';
import { outerOf } from '../../result-uses.mts';
import {
  calledName,
  carrierCall,
  isPassedOn,
  isWait,
  mappingCallback,
  thenCall,
} from './sites/carried-rows.mts';
import { isCountedSource } from './sites/counted-source.mts';
import {
  choiceOf,
  elementOf,
  isLengthAssertion,
  isPresenceTest,
  isSettledList,
  isWritten,
  parallelPattern,
  runnerCall,
} from './sites/value-sites.mts';
import { asksForNone, capOf, capOfText, isWholeResult, type Cap } from './sites/whole-result.mts';

const QUERY = 'query';
const ROWS = 'rows';
const ROW = 'row';
const SETTLED = 'settled';
const PIPE = 'pipe';
const ENDS = new Set<string | undefined>(['then', PIPE]);

type Mode = typeof QUERY | typeof ROWS | typeof ROW | typeof SETTLED;
type Held = {
  readonly node: TSESTree.Node;
  readonly mode: Mode;
  readonly result: Mode;
  readonly cap: Cap | undefined;
  readonly rows?: TSESTree.Node;
};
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

function rowOf(held: Held): Held {
  return { ...held, mode: ROW, rows: outerOf(held.node) };
}

function firstRowUses(context: Context, pattern: TSESTree.ArrayPattern, held: Held): Uses {
  const elements = pattern.elements.filter((element) => element !== null);
  return joined(
    elements.map((element) =>
      element.type === AST_NODE_TYPES.Identifier
        ? identifierUses(context, element, rowOf(held))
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

function callbackUses(context: Context, callback: MaybeNode, { result, cap }: Held): Uses {
  return isFunctionNode(callback)
    ? patternUses(context, callback.params[0], { node: callback, mode: result, result, cap })
    : undefined;
}

type Query = { readonly call: TSESTree.CallExpression; readonly cap: Cap | undefined };

function heldBy({ call, cap }: Query, last: string): Held {
  const result = SINGLE_ROW_STEPS.has(last) ? ROW : ROWS;
  return { node: call, mode: SYNCHRONOUS_STEPS.has(last) ? result : QUERY, result, cap };
}

function endUses(context: Context, { name, call }: Step, held: Held): Uses {
  if (name === PIPE && isPassedOn(call)) {
    return [{ ...held, node: call, mode: QUERY }];
  }
  const callback = name === PIPE ? mappingCallback(call) : call.arguments[0];
  return callbackUses(context, callback, held);
}

function queryUses(context: Context, query: Query): Uses {
  const { root, steps } = chainSteps(query.call);
  const end = steps.findIndex((step) => ENDS.has(step.name));
  const last = end === 0 ? calledName(root) : steps.at(end === -1 ? -1 : end - 1)?.name;
  if (last === undefined || PAIR_STEP.test(last)) {
    return undefined;
  }
  const held = heldBy(query, last);
  const step = steps[end];
  return step === undefined ? [held] : endUses(context, step, held);
}

function pendingUses(context: Context, held: Held): Uses {
  const site = outerOf(held.node);
  if (isCountedSource(context, site)) {
    return [];
  }
  const run = runnerCall(site);
  if (run !== undefined) {
    return [{ node: run, mode: ROWS, result: ROWS, cap: held.cap }];
  }
  const call = nextStep(site);
  return call === undefined
    ? patternUses(context, parallelPattern(context, site), {
        ...held,
        mode: isSettledList(site) ? SETTLED : held.result,
      })
    : queryUses(context, { call: outermostCall(call), cap: held.cap });
}

function outcomeUses(member: TSESTree.MemberExpression, held: Held): Uses {
  const name = memberName(member);
  if (name === 'value') {
    return [{ ...held, node: member, mode: held.result }];
  }
  return name === 'status' || name === 'reason' ? [] : undefined;
}

function memberUses(member: TSESTree.MemberExpression, held: Held): Uses {
  if (held.mode === SETTLED) {
    return outcomeUses(member, held);
  }
  const name = memberName(member);
  if (COUNTS.has(name)) {
    return isWritten(member) ? undefined : [];
  }
  if (name === ROWS) {
    return [{ ...held, node: member }];
  }
  const element = elementOf(member, name);
  return element && [{ ...rowOf(held), node: element }];
}

function passedOn(context: Context, site: TSESTree.Node, held: Held): Held | undefined {
  const choice = choiceOf(site);
  if (choice !== undefined) {
    return { ...held, node: choice };
  }
  const result = held.mode === QUERY ? held.result : held.mode;
  const call = carrierCall(context, site) ?? (held.mode === QUERY ? undefined : thenCall(site));
  return call && { ...held, node: call, mode: QUERY, result };
}

function rowsUses(site: TSESTree.Node, held: Held): Uses {
  const { parent } = site;
  return (held.mode === ROWS || held.mode === SETTLED) &&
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
  const passed = passedOn(context, site, held);
  if (passed !== undefined) {
    return [passed];
  }
  return held.mode === QUERY ? pendingUses(context, held) : rowsUses(site, held);
}

function isWhole(context: Context, site: TSESTree.Node, { mode, cap, rows }: Held): boolean {
  return (
    mode !== QUERY &&
    mode !== SETTLED &&
    cap !== undefined &&
    isWholeResult(context, site, { rows: rows ?? site, cap })
  );
}

function heldUses(context: Context, held: Held): Uses {
  const site = outerOf(held.node);
  if (isWhole(context, site, held)) {
    return [];
  }
  const { parent } = site;
  if (parent?.type === AST_NODE_TYPES.VariableDeclarator && parent.init === site) {
    return patternUses(context, parent.id, held);
  }
  if (isWait(parent)) {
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

export function readsNoOrder(
  context: Context,
  query: TSESTree.CallExpression,
  limit: MaybeNode,
): boolean {
  const cap = capOf(context, limit);
  return (
    asksForNone(cap) || allCounted(context, queryUses(context, { call: outermostCall(query), cap }))
  );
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
  const cap = capOfText(text, source);
  const start =
    call === undefined
      ? [{ node: text, mode: QUERY, result: ROWS, cap } as const]
      : queryUses(context, { call: outermostCall(call), cap });
  return isSingleSelect && (asksForNone(cap) || allCounted(context, start));
}
