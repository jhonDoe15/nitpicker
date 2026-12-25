import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../../shared/lists/lists.mts';
import { contains, variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import { isPlainPath } from '../../../repeated-work/support/plain-paths.mts';
import type { FileContext } from '../../../typed/node-views.mts';
import { isFunction } from '../../../typed/syntax-views.mts';
import { allNodes, memberName } from '../repeated-runs.mts';
import { changesWithin } from './changes.mts';
import { functionMade, isMemberRead, isMethodOwner, isPolling } from './reads.mts';

type Definition = TSESLint.Scope.Definition;
type Input =
  | { readonly parameter: number }
  | { readonly around: TSESTree.Node }
  | { readonly value: TSESTree.Node };
export type Inputs = {
  readonly parameters: ReadonlySet<number>;
  readonly around: readonly TSESTree.Node[];
};

type Read = { readonly code: TSESTree.Node; readonly name: TSESTree.Identifier };

const { DefinitionType } = TSESLint.Scope;
const HOLDING: ReadonlySet<string> = new Set([DefinitionType.Parameter, DefinitionType.Variable]);
const VARYING = new Set<string>(['AwaitExpression', 'ThisExpression', 'YieldExpression']);
const VARYING_CALLS: ReadonlySet<string> = new Set([
  'Date.now',
  'Math.random',
  'crypto.randomUUID',
  'performance.now',
]);

function parameterInput(code: TSESTree.Node, { name }: Definition): Input[] | undefined {
  const params = isFunction(code) ? code.params : [];
  const parameter = params.findIndex(
    (param) => param.type !== AST_NODE_TYPES.RestElement && contains(param, name),
  );
  return parameter === -1 ? undefined : [{ parameter }];
}

function constantInput(definition: Definition): Input[] | undefined {
  if (definition.type !== DefinitionType.Variable || definition.parent.kind !== 'const') {
    return undefined;
  }
  const value = definition.node.init;
  return value !== null && isPlainPath(value) ? [{ value }] : undefined;
}

function heldInput(
  module: FileContext,
  { code, name }: Read,
  definition: Definition,
): Input[] | undefined {
  if (changesWithin(module, name) || (isPolling(code) && isMemberRead(name))) {
    return undefined;
  }
  if (!contains(code, definition.name)) {
    return [{ around: definition.name }];
  }
  return definition.type === DefinitionType.Parameter
    ? parameterInput(code, definition)
    : constantInput(definition);
}

function globalInput(name: TSESTree.Identifier): Input[] | undefined {
  return name.name === 'arguments' || isMemberRead(name) || isVaryingCall(name) ? undefined : [];
}

function isVaryingCall({ name, parent }: TSESTree.Identifier): boolean {
  return (
    parent.type === AST_NODE_TYPES.MemberExpression &&
    VARYING_CALLS.has(`${name}.${memberName(parent) ?? ''}`)
  );
}

function sharedInput(
  module: FileContext,
  { code, name }: Read,
  definition: Definition,
): Input[] | undefined {
  const isSteady = isMethodOwner(name) || !changesWithin(module, name);
  return isSteady && !contains(code, definition.name) ? [] : undefined;
}

function nameInput(
  module: FileContext,
  { code, expression }: { readonly code: TSESTree.Node; readonly expression: TSESTree.Node },
  name: TSESTree.Identifier,
): Input[] | undefined {
  const definition = variableNamed(module.sourceCode, name)?.defs[0];
  if (definition === undefined) {
    return globalInput(name);
  }
  if (contains(expression, definition.name) || definition.type === DefinitionType.Type) {
    return [];
  }
  const made = functionMade(definition);
  if (made !== undefined) {
    return [{ value: made }];
  }
  return HOLDING.has(definition.type)
    ? heldInput(module, { code, name }, definition)
    : sharedInput(module, { code, name }, definition);
}

function inputsIn(
  module: FileContext,
  code: TSESTree.Node,
  expression: TSESTree.Node,
): Input[] | undefined {
  const nodes = allNodes(expression);
  if (nodes.some(({ type }) => VARYING.has(type))) {
    return undefined;
  }
  const read = nodes
    .filter((node) => node.type === AST_NODE_TYPES.Identifier)
    .map((name) => nameInput(module, { code, expression }, name));
  const known = read.filter((inputs) => inputs !== undefined);
  return known.length < read.length ? undefined : known.flat();
}

export function inputsOf(
  module: FileContext,
  code: TSESTree.Node,
  expressions: readonly TSESTree.Node[],
): Inputs | undefined {
  const read: Input[] = [];
  const pending = new Set(expressions);
  for (const expression of pending) {
    const inputs = inputsIn(module, code, expression);
    if (inputs === undefined) {
      return undefined;
    }
    appendAll(read, inputs);
    for (const value of inputs.flatMap((input) => ('value' in input ? [input.value] : []))) {
      pending.add(value);
    }
  }
  return {
    parameters: new Set(read.flatMap((input) => ('parameter' in input ? [input.parameter] : []))),
    around: read.flatMap((input) => ('around' in input ? [input.around] : [])),
  };
}
