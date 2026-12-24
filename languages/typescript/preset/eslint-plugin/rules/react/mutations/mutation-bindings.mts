import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, type SourceCode } from '../../typed/node-views.mts';

export type Mutation = {
  readonly hook: TSESTree.CallExpression;
  readonly triggers: ReadonlyMap<TSESTree.CallExpression, 'mutate' | 'mutateAsync'>;
  readonly looseUses: boolean;
  readonly failureRead: boolean;
};

const readNames = new Set(['error', 'isError', 'status', 'failureReason', 'isIdle']);
const harmlessNames = new Set([
  'isPending',
  'isLoading',
  'isSuccess',
  'data',
  'reset',
  'variables',
]);

type Trigger = 'mutate' | 'mutateAsync';

function isTrigger(name: string | undefined): name is Trigger {
  return name === 'mutate' || name === 'mutateAsync';
}

function calleeReferences(
  variable: TSESLint.Scope.Variable,
  kind: Trigger,
  found: Map<TSESTree.CallExpression, Trigger>,
): boolean {
  let loose = false;
  for (const reference of variable.references) {
    const { identifier, init } = reference;
    if (init === true || identifier.type !== AST_NODE_TYPES.Identifier) {
      continue;
    }
    const parent = identifier.parent;
    if (parent.type === AST_NODE_TYPES.CallExpression && parent.callee === identifier) {
      found.set(parent, kind);
    } else {
      loose = true;
    }
  }
  return loose;
}

type Reading = { readonly failureRead: boolean; readonly loose: boolean };
type Found = Map<TSESTree.CallExpression, Trigger>;
type Site = {
  readonly sourceCode: SourceCode;
  readonly declarator: TSESTree.VariableDeclarator;
  readonly hook: TSESTree.CallExpression;
};

const UNREAD: Reading = { failureRead: false, loose: false };
const FAILURE_READ: Reading = { failureRead: true, loose: false };

function readProperty(
  property: TSESTree.ObjectPattern['properties'][number],
  variables: readonly TSESLint.Scope.Variable[],
  found: Found,
): Reading {
  if (property.type !== AST_NODE_TYPES.Property || property.computed) {
    return FAILURE_READ;
  }
  const key = nameOf(property.key);
  if (readNames.has(String(key))) {
    return FAILURE_READ;
  }
  const target =
    property.value.type === AST_NODE_TYPES.AssignmentPattern ? property.value.left : property.value;
  if (isTrigger(key) && target.type === AST_NODE_TYPES.Identifier) {
    const variable = variables.find(({ name }) => name === target.name);
    return {
      failureRead: false,
      loose: variable !== undefined && calleeReferences(variable, key, found),
    };
  }
  return { failureRead: false, loose: key === undefined };
}

function summarized(site: Site, found: Found, readings: readonly Reading[]): Mutation {
  return {
    hook: site.hook,
    triggers: found,
    looseUses: readings.some(({ loose }) => loose),
    failureRead: readings.some(({ failureRead }) => failureRead),
  };
}

function patternBinding(site: Site, pattern: TSESTree.ObjectPattern): Mutation {
  const found: Found = new Map();
  const variables = site.sourceCode.getDeclaredVariables(site.declarator);
  const readings = pattern.properties.map((property) => readProperty(property, variables, found));
  return summarized(site, found, readings);
}

function readUse(reference: TSESLint.Scope.Reference, found: Found): Reading {
  const { identifier } = reference;
  const parent = identifier.parent;
  if (reference.init === true) {
    return UNREAD;
  }
  if (
    parent.type !== AST_NODE_TYPES.MemberExpression ||
    parent.object !== identifier ||
    parent.computed
  ) {
    return FAILURE_READ;
  }
  return readMember(parent, found);
}

function readMember(member: TSESTree.MemberExpressionNonComputedName, found: Found): Reading {
  const name = nameOf(member.property);
  const call = member.parent;
  if (isTrigger(name) && call.type === AST_NODE_TYPES.CallExpression && call.callee === member) {
    found.set(call, name);
    return UNREAD;
  }
  if (isTrigger(name)) {
    return { failureRead: false, loose: true };
  }
  const property = member.property.name;
  return { failureRead: readNames.has(property) || !harmlessNames.has(property), loose: false };
}

function wholeBinding(site: Site, id: TSESTree.Identifier): Mutation {
  const found: Found = new Map();
  const readings = site.sourceCode
    .getDeclaredVariables(site.declarator)
    .filter(({ name }) => name === id.name)
    .flatMap((variable) => variable.references)
    .map((reference) => readUse(reference, found));
  return summarized(site, found, readings);
}

export function mutationBinding(
  sourceCode: SourceCode,
  declarator: TSESTree.VariableDeclarator,
  hook: TSESTree.CallExpression,
): Mutation | undefined {
  const site = { sourceCode, declarator, hook };
  if (declarator.id.type === AST_NODE_TYPES.ObjectPattern) {
    return patternBinding(site, declarator.id);
  }
  return declarator.id.type === AST_NODE_TYPES.Identifier
    ? wholeBinding(site, declarator.id)
    : undefined;
}
