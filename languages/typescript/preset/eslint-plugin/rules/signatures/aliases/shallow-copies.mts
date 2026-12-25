import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, resolveFunction } from '../../analysis/constant-resolution.mts';
import {
  isFunction,
  unwrapOf,
  ASSERTION_FORMS,
  type FunctionNode,
} from '../../typed/syntax-views.mts';
import { nameOf } from '../../typed/node-views.mts';
import { chainOf } from '../../../../../../../shared/traversal.mts';
import { returnedValues } from '../../comparisons/comparator-outcomes.mts';
import { changedParameter } from '../parameter-owners.mts';
import { isObjectAssign } from '../parameter-copies.mts';
import { parameterWalk, type Mutation, type MutationScope } from './mutations.mts';

type Copy = { readonly sources: readonly TSESTree.Node[]; readonly own: ReadonlySet<string> };

function objectCopy(node: TSESTree.ObjectExpression): Copy {
  const sources: TSESTree.Node[] = [];
  const own = new Set<string>();
  for (const property of node.properties) {
    if (property.type === AST_NODE_TYPES.SpreadElement) {
      sources.push(property.argument);
    } else {
      own.add(String(nameOf(property.key)));
    }
  }
  return { sources, own };
}

function helperCopy(scope: MutationScope, call: TSESTree.CallExpression): Copy | undefined {
  const helper = resolveFunction(scope, call.callee);
  if (helper === undefined || !isFunction(helper)) {
    return undefined;
  }
  const values = returnedValues(helper).map((value) => unwrapOf(value, ASSERTION_FORMS));
  const copies = values.flatMap((value) =>
    value.type === AST_NODE_TYPES.ObjectExpression ? [objectCopy(value)] : [],
  );
  if (
    copies.length === 0 ||
    copies.length !== values.length ||
    copies.some((copy) => copy.own.size > 0)
  ) {
    return undefined;
  }
  return {
    sources: argumentsFor(
      helper,
      call,
      copies.flatMap((copy) => copy.sources),
    ),
    own: new Set(),
  };
}

function argumentsFor(
  helper: FunctionNode,
  call: TSESTree.CallExpression,
  sources: readonly TSESTree.Node[],
): TSESTree.Node[] {
  const passed = new Map<string | undefined, TSESTree.Node | undefined>(
    helper.params.flatMap((param, index) =>
      param.type === AST_NODE_TYPES.Identifier ? [[param.name, call.arguments[index]]] : [],
    ),
  );
  return sources.flatMap((source) => {
    const argument = passed.get(nameOf(source));
    return argument === undefined ? [] : [argument];
  });
}

function copyOf(scope: MutationScope, init: TSESTree.Node): Copy | undefined {
  const value = unwrapOf(init, ASSERTION_FORMS);
  if (value.type === AST_NODE_TYPES.ObjectExpression) {
    return objectCopy(value);
  }
  if (value.type !== AST_NODE_TYPES.CallExpression) {
    return undefined;
  }
  const [target, ...rest] = value.arguments;
  if (isObjectAssign(value) && target?.type === AST_NODE_TYPES.ObjectExpression) {
    const base = objectCopy(target);
    return { sources: [...base.sources, ...rest], own: base.own };
  }
  return helperCopy(scope, value);
}

function chain(object: TSESTree.Node): { root: TSESTree.Identifier; first: string } | undefined {
  const members = chainOf<TSESTree.Node>(unwrapOf(object, ASSERTION_FORMS), (current) =>
    current.type === AST_NODE_TYPES.MemberExpression
      ? unwrapOf(current.object, ASSERTION_FORMS)
      : undefined,
  );
  const root = members.at(-1);
  const innermost = members.slice(0, -1).at(-1);
  const first =
    innermost?.type === AST_NODE_TYPES.MemberExpression && !innermost.computed
      ? nameOf(innermost.property)
      : undefined;
  return root?.type === AST_NODE_TYPES.Identifier && first !== undefined
    ? { root, first }
    : undefined;
}

function reassigned(variable: TSESLint.Scope.Variable, first: string): boolean {
  return variable.references.some(({ identifier }) => {
    const member = identifier.parent;
    const assigned: TSESTree.Node | undefined = member.parent;
    return (
      member.type === AST_NODE_TYPES.MemberExpression &&
      nameOf(member.property) === first &&
      assigned?.type === AST_NODE_TYPES.AssignmentExpression &&
      assigned.left === member
    );
  });
}

type Copied = { readonly variable: TSESLint.Scope.Variable; readonly init: TSESTree.Node };

function copiedVariable(scope: MutationScope, root: TSESTree.Identifier): Copied | undefined {
  const variable = findVariable(scope, root, root.name);
  const declarator = variable?.defs[0]?.node;
  if (
    variable === undefined ||
    declarator?.type !== AST_NODE_TYPES.VariableDeclarator ||
    declarator.init === null ||
    variable.references.some((reference) => reference.isWrite() && !reference.init)
  ) {
    return undefined;
  }
  return { variable, init: declarator.init };
}

export function nestedCopyWrite(
  scope: MutationScope,
  mutation: Mutation,
  node: TSESTree.Node,
): ReturnType<typeof changedParameter> {
  const found = chain(mutation.object);
  const copied = found === undefined ? undefined : copiedVariable(scope, found.root);
  if (
    found === undefined ||
    copied === undefined ||
    mutation.object.type !== AST_NODE_TYPES.MemberExpression
  ) {
    return undefined;
  }
  const copy = copyOf(scope, copied.init);
  const walk = parameterWalk(scope);
  if (copy === undefined || copy.own.has(found.first) || reassigned(copied.variable, found.first)) {
    return undefined;
  }
  return copy.sources
    .map((source) => changedParameter(walk, source, node))
    .find((definition) => definition !== undefined);
}
