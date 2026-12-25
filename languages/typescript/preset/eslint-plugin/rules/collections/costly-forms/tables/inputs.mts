import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { contains, variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import { isPlainPath } from '../../../repeated-work/support/plain-paths.mts';
import type { FileContext } from '../../../typed/node-views.mts';
import { isFunction } from '../../../typed/syntax-views.mts';
import { allNodes } from '../repeated-runs.mts';
import { changesWithin } from './changes.mts';

type Definition = TSESLint.Scope.Definition;
type Input =
  | { readonly parameter: number }
  | { readonly around: TSESTree.Node }
  | { readonly value: TSESTree.Node };
export type Inputs = {
  readonly parameters: ReadonlySet<number>;
  readonly around: readonly TSESTree.Node[];
};

const { DefinitionType } = TSESLint.Scope;
const VARYING = new Set<string>(['AwaitExpression', 'ThisExpression', 'YieldExpression']);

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
  { code, name }: { readonly code: TSESTree.Node; readonly name: TSESTree.Identifier },
  definition: Definition,
): Input[] | undefined {
  if (changesWithin(module, name)) {
    return undefined;
  }
  if (!contains(code, definition.name)) {
    return [{ around: definition.name }];
  }
  return definition.type === DefinitionType.Parameter
    ? parameterInput(code, definition)
    : constantInput(definition);
}

function nameInput(
  module: FileContext,
  { code, expression }: { readonly code: TSESTree.Node; readonly expression: TSESTree.Node },
  name: TSESTree.Identifier,
): Input[] | undefined {
  const definition = variableNamed(module.sourceCode, name)?.defs[0];
  if (definition === undefined) {
    return name.name === 'arguments' ? undefined : [];
  }
  if (contains(expression, definition.name)) {
    return [];
  }
  if (definition.type === DefinitionType.Parameter || definition.type === DefinitionType.Variable) {
    return heldInput(module, { code, name }, definition);
  }
  return definition.type === DefinitionType.Type || !contains(code, definition.name)
    ? []
    : undefined;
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
  const parameters = new Set<number>();
  const around: TSESTree.Node[] = [];
  const pending = new Set(expressions);
  for (const expression of pending) {
    const inputs = inputsIn(module, code, expression);
    if (inputs === undefined) {
      return undefined;
    }
    for (const input of inputs) {
      if ('parameter' in input) {
        parameters.add(input.parameter);
      } else if ('around' in input) {
        around.push(input.around);
      } else {
        pending.add(input.value);
      }
    }
  }
  return { parameters, around };
}
