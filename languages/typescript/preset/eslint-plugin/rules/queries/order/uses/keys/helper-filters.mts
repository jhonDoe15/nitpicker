import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../../../shared/lists/lists.mts';
import {
  isFunctionNode,
  resolveConstant,
  soleDefinition,
  stringValue,
} from '../../../../analysis/constant-resolution.mts';
import { functionAt } from '../../../../analysis/imported/source-modules.mts';
import { staticKey, unwrapped } from '../../../../security/security-values.mts';
import { nameOf, type FileContext } from '../../../../typed/node-views.mts';
import { soleReturnedValue } from '../../../../typed/syntax-views.mts';
import { declaredLabel } from '../table-names.mts';
import {
  columnOf,
  isClosed,
  isOptional,
  isValue,
  valueTexts,
  type Column,
  type Part,
  type Passed,
  type Tables,
} from './column-facts.mts';

type Slot = {
  readonly pattern: TSESTree.Node;
  readonly value: Part | undefined;
  readonly column?: Column;
  readonly sources: readonly Part[];
};

const { DefinitionType } = TSESLint.Scope;
const MAX_HELPERS = 4;

function givenSlot(pattern: TSESTree.Node, value: Part | undefined): Slot {
  return { pattern, value, sources: [] };
}

function openSlot(pattern: TSESTree.Node, sources: readonly Part[]): Slot {
  return { pattern, value: undefined, sources };
}

function argumentSlots(
  parameters: readonly TSESTree.Node[],
  tables: Tables,
  call: TSESTree.CallExpression,
): Slot[] {
  const given = call.arguments.map((node) => ({ tables, node }));
  const spread = given.findIndex(({ node }) => node.type === AST_NODE_TYPES.SpreadElement);
  return parameters.map((parameter, index) => {
    if (parameter.type === AST_NODE_TYPES.RestElement) {
      return openSlot(parameter.argument, given.slice(index));
    }
    return spread === -1 || spread > index
      ? givenSlot(parameter, given[index])
      : openSlot(parameter, given.slice(spread));
  });
}

function isPlain(property: TSESTree.Node): property is TSESTree.Property {
  return staticKey(property) !== undefined;
}

function writtenSlot(
  property: TSESTree.Property,
  tables: Tables,
  object: TSESTree.ObjectExpression,
): Slot {
  const found = object.properties.findLast(
    (other) => !isPlain(other) || staticKey(other) === staticKey(property),
  );
  return found === undefined || isPlain(found)
    ? givenSlot(property.value, found && { tables, node: found.value })
    : openSlot(property.value, [{ tables, node: object }]);
}

function propertySlots(pattern: TSESTree.ObjectPattern, { value, sources }: Slot): Slot[] {
  const from = value === undefined ? sources : [value];
  const target = value && unwrapped(value.tables.resolve(value.node));
  return pattern.properties.map((property) => {
    if (property.type === AST_NODE_TYPES.RestElement) {
      return openSlot(property.argument, from);
    }
    if (value !== undefined && target?.type === AST_NODE_TYPES.ObjectExpression) {
      return writtenSlot(property, value.tables, target);
    }
    const slot = openSlot(property.value, from);
    const owner = value && value.tables.labelOf(unwrapped(value.node));
    return owner === undefined ? slot : { ...slot, column: { owner, name: staticKey(property) } };
  });
}

function defaultSlot({ left, right }: TSESTree.AssignmentPattern, own: Tables, slot: Slot): Slot {
  const other = { tables: own, node: right };
  if (slot.value !== undefined) {
    return { ...slot, pattern: left };
  }
  return slot.sources.length === 0
    ? givenSlot(left, other)
    : { ...slot, pattern: left, sources: [...slot.sources, other] };
}

function innerSlots(own: Tables, slot: Slot): Slot[] {
  const { pattern, value, sources } = slot;
  if (pattern.type === AST_NODE_TYPES.AssignmentPattern) {
    return [defaultSlot(pattern, own, slot)];
  }
  if (pattern.type === AST_NODE_TYPES.ObjectPattern) {
    return propertySlots(pattern, slot);
  }
  if (pattern.type === AST_NODE_TYPES.RestElement) {
    return [{ ...slot, pattern: pattern.argument }];
  }
  const elements = pattern.type === AST_NODE_TYPES.ArrayPattern ? pattern.elements : [];
  const from = value === undefined ? sources : [value];
  return elements.filter((element) => element !== null).map((element) => openSlot(element, from));
}

function passedValue({ tables, node }: Part): Passed {
  const target = unwrapped(tables.resolve(node));
  return {
    label: tables.labelOf(unwrapped(node)),
    column: stringValue(target) === undefined ? columnOf(tables, target) : undefined,
    isValue: isValue(tables, node),
    isOptional: isOptional(tables, node),
    texts: valueTexts(tables, target),
  };
}

function passedBy({ pattern, value, column, sources }: Slot): (readonly [string, Passed])[] {
  const name = nameOf(pattern);
  if (name === undefined || (value === undefined && sources.length === 0)) {
    return [];
  }
  const open = {
    label: `(${name})`,
    column,
    isValue: isClosed(sources),
    isOptional: false,
    texts: [],
  };
  return [[name, value === undefined ? open : passedValue(value)]];
}

function passedValues(own: Tables, given: readonly Slot[]): ReadonlyMap<string, Passed> {
  const slots = [...given];
  for (const slot of slots) {
    appendAll(slots, innerSlots(own, slot));
  }
  return new Map(slots.flatMap(passedBy));
}

function takenColumn(module: FileContext, node: TSESTree.Node): Column | undefined {
  const definition =
    node.type === AST_NODE_TYPES.Identifier ? soleDefinition(module, node) : undefined;
  if (definition?.type !== DefinitionType.Variable || definition.node.init === null) {
    return undefined;
  }
  const { id, init } = definition.node;
  const properties = id.type === AST_NODE_TYPES.ObjectPattern ? id.properties : [];
  const property = properties.find(({ value }) => value === definition.name);
  return property && { owner: declaredLabel(module, unwrapped(init)), name: staticKey(property) };
}

function calledPart(tables: Tables, call: TSESTree.CallExpression): Part | undefined {
  const { module, depth } = tables;
  const place =
    module === undefined || depth >= MAX_HELPERS
      ? undefined
      : functionAt(module, unwrapped(call.callee));
  if (place === undefined || !isFunctionNode(place.node)) {
    return undefined;
  }
  const node = soleReturnedValue(place.node);
  const written = tables.labelOf(call);
  const own: Tables = {
    ...tables,
    ...tablesIn(place.module, new Map()),
    depth: depth + 1,
    pick: (condition) => tables.pick(`${written} ${condition}`),
  };
  const passed = passedValues(own, argumentSlots(place.node.params, tables, call));
  return node && { node, tables: { ...own, ...tablesIn(place.module, passed) } };
}

export function tablesIn(
  module: FileContext,
  passed: ReadonlyMap<string, Passed>,
): Pick<Tables, 'called' | 'labelOf' | 'module' | 'passed' | 'resolve' | 'taken'> {
  return {
    module,
    passed,
    called: calledPart,
    taken: (node) => takenColumn(module, node),
    resolve: (node) => resolveConstant(module, node),
    labelOf: (node) => passed.get(nameOf(node) ?? '')?.label ?? declaredLabel(module, node),
  };
}
