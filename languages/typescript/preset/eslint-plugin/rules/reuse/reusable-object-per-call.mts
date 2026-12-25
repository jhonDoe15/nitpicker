import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { hoistFormatterFix } from '../../fixes/reuse/hoist-formatter-fix.mts';
import { suggestible } from '../../fixes/support/descriptors.mts';
import {
  findVariable,
  isFunctionNode,
  referencesOf,
  type SourceContext,
} from '../analysis/constant-resolution.mts';
import type { FunctionNode } from '../typed/node-views.mts';
import { ancestorsOf } from '../analysis/ancestry/ancestry.mts';
import { chainOf } from '../../../../../../shared/traversal.mts';
import { constantArguments, constantList, usesDefaultLocale } from './constant-arguments.mts';
import { builtPerCall, librariesOf, type Libraries } from './fixed-values/built-per-call.mts';
import { localePerItem } from './fixed-values/locale-per-item.mts';
import { INTL_PREFIX, sharedType, type Call } from './kinds/construction-kinds.mts';
import { enclosingFunction, inCatch, runsOnce } from './kinds/per-call.mts';
import { builtRepeatedly, handlerFacts } from './repeats/schema-places.mts';

const KEEPING_OPERATORS = new Set(['??=', '||=']);
const SCHEMA_USES = new Set(['compile', 'validate', 'compileAsync', 'validateSchema']);

function declaredOutside(context: SourceContext, target: TSESTree.Node, fn: FunctionNode): boolean {
  const variable =
    target.type === AST_NODE_TYPES.Identifier
      ? findVariable(context, target, target.name)
      : undefined;
  const declaration = variable?.defs.at(0)?.node;
  return declaration !== undefined && !ancestorsOf(declaration).includes(fn) && declaration !== fn;
}

function isStoreCall(node: TSESTree.Node | undefined, value: TSESTree.Node): boolean {
  return (
    node?.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression &&
    !node.callee.computed &&
    node.callee.property.name === 'set' &&
    node.arguments.some((argument) => argument === value)
  );
}

function handedOut(node: TSESTree.Node, fn: FunctionNode): boolean {
  const value = chainOf<TSESTree.Node>(node, (link) =>
    link.parent?.type === AST_NODE_TYPES.Property && link.parent.value === link
      ? link.parent.parent
      : undefined,
  ).reduce((_inner, outer) => outer, node);
  const { parent } = value;
  return (
    parent?.type === AST_NODE_TYPES.ReturnStatement ||
    (parent === fn && fn.body === value) ||
    isStoreCall(parent, value)
  );
}

function inReturnedFunction(
  identifier: TSESTree.Identifier | TSESTree.JSXIdentifier,
  fn: FunctionNode,
): boolean {
  return ancestorsOf(identifier).some(
    (ancestor) => isFunctionNode(ancestor) && ancestor !== fn && handedOut(ancestor, fn),
  );
}

function escapes(context: SourceContext, target: TSESTree.Node, fn: FunctionNode): boolean {
  const references =
    target.type === AST_NODE_TYPES.Identifier ? referencesOf(context, target, target.name) : [];
  return references.some(
    ({ identifier }) => handedOut(identifier, fn) || inReturnedFunction(identifier, fn),
  );
}

function keptByAssignment(
  context: SourceContext,
  assignment: TSESTree.AssignmentExpression,
  fn: FunctionNode,
): boolean {
  return (
    KEEPING_OPERATORS.has(assignment.operator) ||
    assignment.left.type === AST_NODE_TYPES.MemberExpression ||
    declaredOutside(context, assignment.left, fn) ||
    escapes(context, assignment.left, fn)
  );
}

function kept(context: SourceContext, node: Call, fn: FunctionNode): boolean {
  const { parent } = node;
  if (handedOut(node, fn)) {
    return true;
  }
  if (parent.type === AST_NODE_TYPES.VariableDeclarator && parent.init === node) {
    return escapes(context, parent.id, fn);
  }
  return (
    parent.type === AST_NODE_TYPES.AssignmentExpression &&
    parent.right === node &&
    keptByAssignment(context, parent, fn)
  );
}

function perCall(context: SourceContext, node: Call): boolean {
  const fn = enclosingFunction(node);
  return fn !== undefined && !runsOnce(fn) && !inCatch(node, fn) && !kept(context, node, fn);
}

function memberOf(node: TSESTree.Node): TSESTree.MemberExpression | undefined {
  const { parent } = node;
  return parent?.type === AST_NODE_TYPES.MemberExpression &&
    parent.object === node &&
    !parent.computed &&
    parent.property.type === AST_NODE_TYPES.Identifier
    ? parent
    : undefined;
}

function usedThrough(context: SourceContext, node: Call): TSESTree.MemberExpression[] {
  const { parent } = node;
  const direct = memberOf(node);
  if (direct !== undefined) {
    return [direct];
  }
  if (
    parent.type !== AST_NODE_TYPES.VariableDeclarator ||
    parent.id.type !== AST_NODE_TYPES.Identifier
  ) {
    return [];
  }
  return referencesOf(context, parent.id, parent.id.name)
    .filter(({ identifier }) => identifier !== parent.id)
    .map(({ identifier }) => memberOf(identifier))
    .filter((member) => member !== undefined);
}

function onlyReadsOptions(context: SourceContext, node: Call): boolean {
  const members = usedThrough(context, node);
  return (
    members.length > 0 &&
    members.every(
      (member) =>
        member.property.type === AST_NODE_TYPES.Identifier &&
        member.property.name === 'resolvedOptions',
    )
  );
}

function varyingSchema(context: SourceContext, node: Call): boolean {
  return usedThrough(context, node).some(({ parent, property }) => {
    const [schema] = parent.type === AST_NODE_TYPES.CallExpression ? parent.arguments : [];
    return (
      property.type === AST_NODE_TYPES.Identifier &&
      SCHEMA_USES.has(property.name) &&
      schema !== undefined &&
      !constantList(context, [schema])
    );
  });
}

function reportable(context: SourceContext, node: Call, type: string): boolean {
  const intl = type.startsWith(INTL_PREFIX);
  return (
    constantArguments(context, node) &&
    !(intl && (usesDefaultLocale(context, node) || onlyReadsOptions(context, node))) &&
    perCall(context, node)
  );
}

type MessageIds =
  'perCall' | 'cacheValidator' | 'hoistFormatter' | 'builtPerCall' | 'localePerItem';
type RuleContext = TSESLint.RuleContext<MessageIds, readonly []>;
type Run = {
  readonly context: RuleContext;
  readonly libraries: Libraries;
  readonly calls: TSESTree.CallExpression[];
  readonly schemas: Call[];
};

function checkSchemas({ context, calls, schemas }: Run): void {
  if (schemas.length === 0) {
    return;
  }
  const facts = handlerFacts(context, calls);
  for (const node of schemas.filter((schema) => builtRepeatedly(context, schema, facts))) {
    context.report({ node, messageId: 'builtPerCall', data: { type: 'z.object' } });
  }
}

function checkFixed({ context, libraries, calls, schemas }: Run, node: Call): void {
  const type = builtPerCall(context, libraries, node);
  if (node.type === AST_NODE_TYPES.CallExpression) {
    calls.push(node);
  }
  if (type === 'z.object') {
    schemas.push(node);
  } else if (type !== undefined) {
    context.report({ node, messageId: 'builtPerCall', data: { type } });
  }
  const item =
    node.type === AST_NODE_TYPES.CallExpression ? localePerItem(context, node) : undefined;
  if (item !== undefined) {
    context.report({ node, messageId: 'localePerItem', data: item });
  }
}

function checkShared(context: RuleContext, node: Call): void {
  const type = sharedType(context, node);
  if (type === undefined || !reportable(context, node, type)) {
    return;
  }
  const descriptor = {
    node,
    messageId:
      type.startsWith(INTL_PREFIX) || !varyingSchema(context, node) ? 'perCall' : 'cacheValidator',
    data: { type },
  } as const;
  const hoist = type.startsWith(INTL_PREFIX)
    ? hoistFormatterFix(context.sourceCode, node)
    : undefined;
  context.report(
    suggestible(descriptor, {
      messageId: 'hoistFormatter',
      plan: hoist?.plan,
      data: { name: hoist?.name },
    }),
  );
}

export const rule: TSESLint.RuleModule<
  MessageIds,
  readonly [],
  { readonly requiresTypeChecking: boolean }
> = {
  meta: {
    type: 'suggestion',
    hasSuggestions: true,
    docs: {
      description:
        'Disallow building an Intl formatter, a validator, a schema or a template again on every call',
      requiresTypeChecking: false,
    },
    schema: [],
    messages: {
      perCall:
        'Build `{{ type }}` once and reuse it: with fixed options it is safe to share, and building it loads locale data or compiles schemas on every call. Keep it in a module-level constant or a class field, or cache it by the value that varies.',
      cacheValidator:
        'Do not share one `{{ type }}` here: the schema changes per call, so a shared instance would keep every schema it compiles forever and reject a repeated `$id`. Cache the compiled validator by the schema or its key, and build `{{ type }}` once next to that cache.',
      builtPerCall:
        '`{{ type }}` is built again on every call from parts that never change. Keep it in a constant of the module.',
      localePerItem:
        '`{{ method }}` with options builds a new `{{ formatter }}` for every element, which costs far more than formatting. Build one `{{ formatter }}` before the loop, or as a constant when the locale is fixed, and use it for every element.',
      hoistFormatter: 'Move the formatter to the module constant `{{ name }}`.',
    },
  },
  create(context) {
    const run: Run = {
      context,
      libraries: librariesOf(context.sourceCode.ast),
      calls: [],
      schemas: [],
    };
    function check(node: Call): void {
      checkFixed(run, node);
      checkShared(context, node);
    }
    return {
      NewExpression: check,
      CallExpression: check,
      'Program:exit': () => {
        checkSchemas(run);
      },
    };
  },
};
