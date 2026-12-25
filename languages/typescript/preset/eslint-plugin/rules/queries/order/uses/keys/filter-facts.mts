import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../../../shared/lists/lists.mts';
import { isFunctionNode, stringValue } from '../../../../analysis/constant-resolution.mts';
import { matches } from '../../../../lifecycles/shared/scopes.mts';
import { callName, staticKey, unwrapped } from '../../../../security/security-values.mts';
import { nameOf } from '../../../../typed/node-views.mts';
import { soleReturnedValue } from '../../../../typed/syntax-views.mts';
import { chosen } from './branches.mts';
import {
  columnKey,
  columnOf,
  isOptional,
  isValue,
  ONE_OF,
  NULL,
  ownColumn,
  NONE_OF,
  NOT_NULL,
  VALUE,
  valueFact,
  valueTexts,
  type Fact,
  type Part,
  type Tables,
} from './column-facts.mts';
import { sqlFacts, textFacts } from './sql-facts.mts';

type MaybeNode = TSESTree.Node | undefined;
type Reading = {
  readonly facts: readonly Fact[];
  readonly parts: readonly TSESTree.Node[];
  readonly isWhole: boolean;
  readonly tables?: Tables;
};
export type Conditions = { readonly facts: readonly Fact[]; readonly isWhole: boolean };

const EQUAL_KEYS = new Set<string | undefined>(['equals', '$eq', 'eq']);
const NULL_CALLS = new Map<string | undefined, typeof NULL | typeof NOT_NULL>([
  ['isNull', NULL],
  ['isNotNull', NOT_NULL],
]);
const EXCLUDING_CALLS = new Set<string | undefined>(['ne', 'notInArray']);
const COMPARISON_SIZE = 3;
const EQUAL_SIGN = /^={1,2}$/u;

function ofFacts(facts: readonly Fact[]): Reading {
  return { facts, parts: [], isWhole: facts.length > 0 };
}

function ofParts(parts: readonly TSESTree.Node[]): Reading {
  return { facts: [], parts, isWhole: parts.length > 0 };
}

export function comparisonFacts(tables: Tables, args: readonly TSESTree.Node[]): Fact[] {
  const [column, operator, value] = args;
  return args.length === COMPARISON_SIZE && matches(EQUAL_SIGN, stringValue(unwrapped(operator)))
    ? valueFact(tables, column, value)
    : [];
}

function equalityFacts(tables: Tables, [left, right]: readonly TSESTree.Node[]): Fact[] {
  const sides = [
    { column: left, value: right },
    { column: right, value: left },
  ];
  return sides
    .filter(({ column }) => stringValue(unwrapped(column)) === undefined)
    .flatMap(({ column, value }) => valueFact(tables, column, value));
}

function allTexts(tables: Tables, { elements }: TSESTree.ArrayExpression): string[] {
  const texts = elements.flatMap((element) => valueTexts(tables, element ?? undefined));
  return texts.length === elements.length ? texts : [];
}

function listFacts(tables: Tables, [column, list]: readonly TSESTree.Node[]): Fact[] {
  const name = ownColumn(tables, column);
  const target = list && unwrapped(tables.resolve(list));
  if (name === undefined || target?.type !== AST_NODE_TYPES.ArrayExpression) {
    return [];
  }
  const only = target.elements.length === 1 ? target.elements[0] : undefined;
  if (only && only.type !== AST_NODE_TYPES.SpreadElement) {
    return valueFact(tables, column, only);
  }
  return [{ column: name, kind: ONE_OF, texts: allTexts(tables, target) }];
}

function hasElement(tables: Tables, list: MaybeNode): boolean {
  const target = list && unwrapped(tables.resolve(list));
  return (
    target?.type === AST_NODE_TYPES.ArrayExpression &&
    target.elements.some((element) => element?.type !== AST_NODE_TYPES.SpreadElement)
  );
}

function excludedFacts(tables: Tables, call: TSESTree.CallExpression): Fact[] {
  const [column, excluded] = call.arguments;
  if (callName(call) !== 'ne' && !hasElement(tables, excluded)) {
    return [];
  }
  const facts =
    callName(call) === 'ne'
      ? valueFact(tables, column, excluded)
      : listFacts(tables, call.arguments);
  return facts.map((fact) => ({ ...fact, kind: NONE_OF }));
}

function namedFacts(tables: Tables, call: TSESTree.CallExpression): Fact[] {
  const name = callName(call);
  const nullity = NULL_CALLS.get(name);
  if (nullity !== undefined) {
    const column = ownColumn(tables, call.arguments[0]);
    return column === undefined ? [] : [{ column, kind: nullity, texts: [] }];
  }
  if (name === 'inArray') {
    return listFacts(tables, call.arguments);
  }
  if (EXCLUDING_CALLS.has(name)) {
    return excludedFacts(tables, call);
  }
  return name === 'eq'
    ? equalityFacts(tables, call.arguments)
    : comparisonFacts(tables, call.arguments);
}

function listed(node: TSESTree.Node): TSESTree.Node[] {
  const target = unwrapped(node);
  return target.type === AST_NODE_TYPES.ArrayExpression
    ? target.elements.filter((element) => element !== null)
    : [target];
}

function comparedValue(value: TSESTree.Node): MaybeNode {
  const target = unwrapped(value);
  if (target.type !== AST_NODE_TYPES.ObjectExpression) {
    return target;
  }
  const [only, ...others] = target.properties;
  return others.length === 0 &&
    only?.type === AST_NODE_TYPES.Property &&
    EQUAL_KEYS.has(staticKey(only))
    ? only.value
    : undefined;
}

function propertyFacts(tables: Tables, property: TSESTree.Property): Fact[] {
  const isPlain = !property.computed && nameOf(property.key) !== undefined;
  const written = isPlain ? undefined : ownColumn(tables, property.key);
  const column = written ?? staticKey(property);
  const value = comparedValue(property.value);
  return column !== undefined && value && isValue(tables, value) && !isOptional(tables, value)
    ? [{ column: columnKey(column), kind: VALUE, texts: valueTexts(tables, value) }]
    : [];
}

function objectReading(tables: Tables, object: TSESTree.ObjectExpression): Reading {
  const spread = object.properties.findLastIndex(
    (property) => property.type === AST_NODE_TYPES.SpreadElement,
  );
  const properties = object.properties
    .slice(spread + 1)
    .filter((property) => property.type === AST_NODE_TYPES.Property);
  return {
    facts: properties.flatMap((property) => propertyFacts(tables, property)),
    parts: properties
      .filter((property) => staticKey(property) === 'AND')
      .flatMap((property) => listed(property.value)),
    isWhole: false,
  };
}

function templateReading(tables: Tables, target: TSESTree.TaggedTemplateExpression): Reading {
  return nameOf(target.tag) === 'sql'
    ? { ...sqlFacts(tables, target.quasi), parts: [] }
    : ofParts([]);
}

function callReading(tables: Tables, call: TSESTree.CallExpression): Reading {
  if (callName(call) === 'and') {
    return ofParts(call.arguments.flatMap(listed));
  }
  const helper = tables.called(tables, call);
  return helper === undefined
    ? ofFacts(namedFacts(tables, call))
    : { ...ofParts([helper.node]), tables: helper.tables };
}

function flagFacts(tables: Tables, target: TSESTree.Node): Fact[] {
  const { owner, name } = columnOf(tables, target) ?? {};
  return owner === undefined || owner !== tables.wanted || name === undefined
    ? []
    : [{ column: columnKey(name), kind: VALUE, texts: ['true'] }];
}

function targetReading(tables: Tables, target: TSESTree.Node): Reading {
  const text = stringValue(target);
  if (text !== undefined) {
    return ofFacts(textFacts(tables, text));
  }
  if (isFunctionNode(target)) {
    const returned = soleReturnedValue(target);
    return ofParts(returned === undefined ? [] : [returned]);
  }
  if (target.type === AST_NODE_TYPES.TaggedTemplateExpression) {
    return templateReading(tables, target);
  }
  if (target.type === AST_NODE_TYPES.ObjectExpression) {
    return objectReading(tables, target);
  }
  return target.type === AST_NODE_TYPES.CallExpression
    ? callReading(tables, target)
    : ofFacts(flagFacts(tables, target));
}

function reading(tables: Tables, node: TSESTree.Node): Reading {
  if (node.type === AST_NODE_TYPES.SpreadElement) {
    const list = chosen(tables, node.argument);
    return ofParts(list === undefined ? [] : listed(list));
  }
  const target = chosen(tables, node);
  return target === undefined ? ofParts([]) : targetReading(tables, target);
}

export function conditionFacts(tables: Tables, condition: MaybeNode): Conditions {
  const pending: Part[] = condition === undefined ? [] : [{ tables, node: condition }];
  const facts: Fact[] = [];
  let isWhole = true;
  for (const { tables: within, node } of pending) {
    const read = reading(within, node);
    const next = read.tables ?? within;
    isWhole &&= read.isWhole;
    appendAll(facts, read.facts);
    appendAll(
      pending,
      read.parts
        .filter((part) => !pending.some((seen) => seen.node === part && seen.tables === next))
        .map((part) => ({ tables: next, node: part })),
    );
  }
  return { facts, isWhole };
}
