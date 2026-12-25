import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  isFunctionNode,
  resolveConstant,
  stringValue,
} from '../../../../analysis/constant-resolution.mts';
import { functionAt } from '../../../../analysis/imported/source-modules.mts';
import { staticKey, unwrapped } from '../../../../security/security-values.mts';
import { nameOf, type FileContext } from '../../../../typed/node-views.mts';
import { soleReturnedValue } from '../../../../typed/syntax-views.mts';
import { columnOf, isValue, valueTexts, type Passed, type Tables } from './column-facts.mts';

type MaybeNode = TSESTree.Node | undefined;
type Binding = { readonly name: string | undefined; readonly value: MaybeNode };
export type Part = { readonly tables: Tables; readonly node: TSESTree.Node };

const MAX_HELPERS = 4;

function propertiesOf(node: TSESTree.Node): TSESTree.Property[] {
  return node.type === AST_NODE_TYPES.ObjectPattern || node.type === AST_NODE_TYPES.ObjectExpression
    ? node.properties.filter((property) => property.type === AST_NODE_TYPES.Property)
    : [];
}

function withoutDefault(node: TSESTree.Node): TSESTree.Node {
  return node.type === AST_NODE_TYPES.AssignmentPattern ? node.left : node;
}

function patternBindings(pattern: TSESTree.Node, value: TSESTree.Node): Binding[] {
  const given = propertiesOf(value);
  return propertiesOf(pattern).map((property) => ({
    name: nameOf(withoutDefault(property.value)),
    value: given.find((other) => staticKey(other) === staticKey(property))?.value,
  }));
}

function bindingsOf(parameter: TSESTree.Node, value: MaybeNode): Binding[] {
  return value === undefined || parameter.type === AST_NODE_TYPES.Identifier
    ? [{ name: nameOf(parameter), value }]
    : patternBindings(parameter, unwrapped(value));
}

function passedValue(tables: Tables, node: TSESTree.Node): Passed {
  const target = unwrapped(tables.resolve(node));
  return {
    label: tables.textOf(unwrapped(node)),
    column: stringValue(target) === undefined ? columnOf(tables, target) : undefined,
    isValue: isValue(tables, target),
    texts: valueTexts(tables, target),
  };
}

function passedValues(
  tables: Tables,
  parameters: readonly TSESTree.Node[],
  call: TSESTree.CallExpression,
): ReadonlyMap<string, Passed> {
  const bindings = parameters.flatMap((parameter, index) =>
    bindingsOf(withoutDefault(parameter), call.arguments[index]),
  );
  return new Map(
    bindings.flatMap(({ name, value }) =>
      name === undefined || value === undefined ? [] : [[name, passedValue(tables, value)]],
    ),
  );
}

/** The parts of the tables that depend on the file and the helper function they are read in. */
export function tablesIn(
  module: FileContext,
  passed: ReadonlyMap<string, Passed>,
): Pick<Tables, 'module' | 'passed' | 'resolve' | 'textOf'> {
  return {
    module,
    passed,
    resolve: (node) => resolveConstant(module, node),
    textOf: (node) => passed.get(nameOf(node) ?? '')?.label ?? module.sourceCode.getText(node),
  };
}

/** What a function of the project returns for a call, when returning it is all the function does. */
export function helperPart(tables: Tables, call: TSESTree.CallExpression): Part | undefined {
  const { module, depth } = tables;
  const place =
    module === undefined || depth >= MAX_HELPERS
      ? undefined
      : functionAt(module, unwrapped(call.callee));
  if (place === undefined || !isFunctionNode(place.node)) {
    return undefined;
  }
  const node = soleReturnedValue(place.node);
  const passed = passedValues(tables, place.node.params, call);
  return (
    node && { node, tables: { ...tables, ...tablesIn(place.module, passed), depth: depth + 1 } }
  );
}
