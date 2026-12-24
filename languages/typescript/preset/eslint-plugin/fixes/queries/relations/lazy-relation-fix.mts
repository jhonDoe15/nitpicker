import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { QueryOrigin } from '../../../rules/effects/lazy-relations.mts';
import type { Relation } from '../../../rules/effects/relations/typeorm-schema.mts';
import type { Context } from '../../../rules/security/security-values.mts';
import { appendingArgument } from '../../support/calls.mts';
import { addingProperty, isPlainObject, keyName } from '../../support/objects.mts';
import { hasCommentIn, inserting, replacing, type FixPlan } from '../../support/ranges.mts';

const FINDERS = new Set(['find', 'findAndCount']);
const BLOCKING_KEYS = new Set(['select', 'join', 'loadRelationIds', 'relationLoadStrategy']);
const IDENTIFIER = /^[A-Za-z_$][\w$]*$/u;
const RELATIONS = 'relations';

function nameOfElement(element: TSESTree.Node | undefined): string | undefined {
  return element?.type === AST_NODE_TYPES.Literal && typeof element.value === 'string'
    ? element.value
    : undefined;
}

function crowded(relation: Relation, loaded: readonly string[]): boolean {
  const { shape } = relation;
  if (shape === undefined) {
    return true;
  }
  if (!shape.many) {
    return false;
  }
  const otherMany = loaded.some((name) => name.includes('.') || shape.siblings.get(name) !== false);
  return shape.eagerMany || otherMany;
}

function arrayPlan(
  context: Context,
  relations: TSESTree.ArrayExpression,
  name: string,
): FixPlan | undefined {
  const last = relations.elements.at(-1);
  const quote =
    last === null || last === undefined ? "'" : context.sourceCode.getText(last).charAt(0);
  const text = `${quote}${name}${quote}`;
  if (last === null || last === undefined) {
    return hasCommentIn(context.sourceCode, relations.range)
      ? undefined
      : replacing(relations.range, `[${text}]`);
  }
  return inserting(last.range[1], `, ${text}`);
}

type Extension = {
  readonly loaded: readonly string[];
  readonly plan: FixPlan | undefined;
};

function extension(
  context: Context,
  options: TSESTree.ObjectExpression,
  name: string,
): Extension | undefined {
  const { sourceCode } = context;
  const value = options.properties.find(
    (each): each is TSESTree.Property => keyName(each) === RELATIONS,
  )?.value;
  if (value === undefined) {
    const plan = addingProperty(sourceCode, options, `${RELATIONS}: ['${name}']`);
    return { loaded: [], plan };
  }
  if (value.type === AST_NODE_TYPES.ArrayExpression) {
    const loaded = value.elements.map((element) => nameOfElement(element ?? undefined));
    return loaded.every((each) => each !== undefined)
      ? { loaded, plan: arrayPlan(context, value, name) }
      : undefined;
  }
  if (!isPlainObject(value)) {
    return undefined;
  }
  const loaded = value.properties.map((property) => String(keyName(property)));
  return { loaded, plan: addingProperty(sourceCode, value, `${name}: true`) };
}

function isBlocked({ properties }: TSESTree.ObjectExpression): boolean {
  return properties.some((property) => BLOCKING_KEYS.has(String(keyName(property))));
}

function isEligible({ call, method, options }: QueryOrigin, name: string): boolean {
  return (
    FINDERS.has(method) &&
    IDENTIFIER.test(name) &&
    call.arguments.length <= options + 1 &&
    call.arguments.every((argument) => argument.type !== AST_NODE_TYPES.SpreadElement)
  );
}

function appendedOptions(
  context: Context,
  { call, options }: QueryOrigin,
  relation: Relation,
): FixPlan | undefined {
  return call.arguments.length === options && !crowded(relation, [])
    ? appendingArgument(context.sourceCode, call, `{ ${RELATIONS}: ['${relation.relation}'] }`)
    : undefined;
}

export function lazyRelationFix(
  context: Context,
  query: QueryOrigin,
  relation: Relation,
): FixPlan | undefined {
  const { call, options: index } = query;
  const name = relation.relation;
  if (!isEligible(query, name)) {
    return undefined;
  }
  const options = call.arguments[index];
  if (options === undefined) {
    return appendedOptions(context, query, relation);
  }
  if (!isPlainObject(options) || isBlocked(options)) {
    return undefined;
  }
  const found = extension(context, options, name);
  return found === undefined || crowded(relation, found.loaded) ? undefined : found.plan;
}
