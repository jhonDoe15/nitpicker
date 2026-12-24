import { fact } from '../../facts.mts';
import { isSimpleSubject } from '../arms/arms.mts';
import { binaryOf, sourceOf } from '../exits.mts';
import { present } from '../../../../near-duplicates/tree/nodes.mts';
import { textOf } from '../../../../values/readers.mts';
import type { Fact, Flow, FlowNode, FlowScope } from '../../typed/decided-types.mts';

type Kind = 'condition' | 'notNull';

type Guarantee = {
  readonly kind?: Kind;
  readonly argument: FlowNode | undefined;
  readonly assertion?: true;
  readonly line?: number | undefined;
};

const NOT_NULL_KIND = 'notNull';
const IS_TRUE = 'isTrue';

const NULL: FlowNode = { kind: 'literal', literal: 'null', value: 'null', children: [] };
const CONDITION = 'condition';
const NOT_NULL = NOT_NULL_KIND;
const JAVA_LIBRARIES = new Map<string, Map<string, Kind>>([
  ['java.util.Objects', new Map([['requireNonNull', NOT_NULL]])],
  [
    'com.google.common.base.Preconditions',
    new Map([
      ['checkArgument', CONDITION],
      ['checkState', CONDITION],
      ['checkNotNull', NOT_NULL],
    ]),
  ],
  [
    'org.springframework.util.Assert',
    new Map([
      [IS_TRUE, CONDITION],
      ['state', CONDITION],
      [NOT_NULL_KIND, NOT_NULL],
    ]),
  ],
  [
    'org.apache.commons.lang3.Validate',
    new Map([
      [IS_TRUE, CONDITION],
      [NOT_NULL_KIND, NOT_NULL],
    ]),
  ],
  [
    'org.apache.commons.lang.Validate',
    new Map([
      [IS_TRUE, CONDITION],
      [NOT_NULL_KIND, NOT_NULL],
    ]),
  ],
]);
const KOTLIN_CALLS = new Map<string, { kind: Kind; assertion?: true }>([
  ['#require()', { kind: CONDITION }],
  ['#check()', { kind: CONDITION }],
  ['#requireNotNull()', { kind: NOT_NULL }],
  ['#checkNotNull()', { kind: NOT_NULL }],
  ['#assert()', { kind: CONDITION, assertion: true as const }],
]);
function importedGuarantee(
  callee: FlowNode,
  argument: FlowNode | undefined,
): Guarantee | undefined {
  const name = present(callee.value);
  const split = name.lastIndexOf('.');
  const kind =
    split < 0 ? undefined : JAVA_LIBRARIES.get(name.slice(0, split))?.get(name.slice(split + 1));
  return kind === undefined ? undefined : { kind, argument };
}

function isStdlibCall(callee: FlowNode, scope: FlowScope): boolean {
  return scope.kotlin && !scope.shadowed.has(callee.text ?? present(callee.value));
}

function namedGuarantee(
  callee: FlowNode,
  argument: FlowNode | undefined,
  scope: FlowScope,
): Guarantee | undefined {
  return (
    importedGuarantee(callee, argument) ??
    (isStdlibCall(callee, scope)
      ? { ...KOTLIN_CALLS.get(present(callee.value)), argument }
      : undefined)
  );
}

function qualifiedGuarantee(
  callee: FlowNode,
  argument: FlowNode | undefined,
): Guarantee | undefined {
  const owner = callee.kind === 'member' ? callee.children[0] : undefined;
  const method =
    owner?.kind === 'name'
      ? JAVA_LIBRARIES.get(textOf(owner.value))?.get(textOf(callee.value))
      : undefined;
  return method === undefined ? undefined : { kind: method, argument };
}

function guaranteeOf(call: FlowNode, scope: FlowScope): Guarantee | undefined {
  const [rawCallee, first] = call.children;
  const callee = present(rawCallee);
  return callee.kind === 'name'
    ? namedGuarantee(callee, first, scope)
    : qualifiedGuarantee(callee, first);
}

function assertOf(node: FlowNode): Guarantee {
  return { kind: CONDITION, argument: node.children[0], assertion: true, line: node.start };
}

function stated({ kind, argument }: Guarantee): { node: FlowNode; holds: boolean } | undefined {
  if (argument === undefined) {
    return undefined;
  }
  if (kind === NOT_NULL) {
    return isSimpleSubject(argument)
      ? { node: binaryOf('!=', argument, NULL), holds: true }
      : undefined;
  }
  return { node: argument, holds: true };
}

function guaranteeAt(node: FlowNode, scope: FlowScope): Guarantee | undefined {
  if (node.kind === 'statement' && node.value === 'assert') {
    return assertOf(node);
  }
  const call = node.kind === 'evaluate' ? node.children[0] : undefined;
  return call?.kind === 'call' ? guaranteeOf(call, scope) : undefined;
}

function reasonOf(node: FlowNode, { assertion }: Guarantee, stating: FlowNode): string {
  const line = String(node.start);
  return assertion === true
    ? `the assert on line ${line} already states this, and assertions may be off at run time`
    : `line ${line} throws unless \`${sourceOf(stating)}\``;
}

export function preconditionFacts(node: FlowNode, flow: Flow): Fact[] {
  const guarantee = guaranteeAt(node, flow.scope);
  if (guarantee?.kind === undefined) {
    return [];
  }
  const found = stated(guarantee);
  if (found === undefined) {
    return [];
  }
  const reason = reasonOf(node, guarantee, found.node);
  const known = fact(found.node, flow.scope, { holds: found.holds, reason });
  return known === undefined
    ? []
    : [{ ...known, ...(guarantee.assertion === true ? { assertion: true as const } : {}) }];
}
