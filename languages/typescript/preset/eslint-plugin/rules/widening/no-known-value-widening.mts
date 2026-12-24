import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable } from '../analysis/constant-resolution.mts';
import { typeServices } from '../security/security-values.mts';
import { ts } from '../typed/typescript-views.mts';
import { knownPredicateCall } from './known-predicates.mts';
import { isNeededByUse } from './unassignable-uses.mts';
import {
  hasWrittenKeys,
  isEmptyCollection,
  isLiteralValue,
  wideningKind,
  type WideningKind,
} from './widened-annotations.mts';

type MessageId = 'dictionary' | 'knownPredicate' | 'opaque';
type Docs = { readonly requiresTypeChecking: boolean };
type Context = Readonly<TSESLint.RuleContext<MessageId, []>>;

function isImportedName(context: Context, value: TSESTree.Expression): boolean {
  const definition =
    value.type === AST_NODE_TYPES.Identifier
      ? findVariable(context, value, value.name)?.defs[0]
      : undefined;
  return definition?.type === TSESLint.Scope.DefinitionType.ImportBinding;
}

function hasKnownType(context: Context, value: TSESTree.Expression): boolean {
  if (isImportedName(context, value)) {
    return false;
  }
  const services = typeServices(context);
  if (services === undefined) {
    return isLiteralValue(value);
  }
  const open = ts.TypeFlags.Any | ts.TypeFlags.Unknown | ts.TypeFlags.Never;
  return !isEmptyCollection(value) && (services.getTypeAtLocation(value).flags & open) === 0;
}

function isWrittenMember(member: TSESTree.MemberExpression): boolean {
  const { parent } = member;
  return (
    (parent.type === AST_NODE_TYPES.AssignmentExpression && parent.left === member) ||
    (parent.type === AST_NODE_TYPES.UnaryExpression && parent.operator === 'delete') ||
    parent.type === AST_NODE_TYPES.UpdateExpression
  );
}

function isAssignTarget(context: Context, identifier: TSESTree.Identifier): boolean {
  const { parent } = identifier;
  return (
    parent.type === AST_NODE_TYPES.CallExpression &&
    parent.arguments[0] === identifier &&
    context.sourceCode.getText(parent.callee) === 'Object.assign'
  );
}

function opensKeysAt(context: Context, identifier: TSESTree.Node): boolean {
  const { parent } = identifier;
  const member =
    parent?.type === AST_NODE_TYPES.MemberExpression && parent.object === identifier
      ? parent
      : undefined;
  const opensKeys =
    member !== undefined &&
    (isWrittenMember(member) ||
      (member.computed && member.property.type !== AST_NODE_TYPES.Literal));
  return (
    opensKeys ||
    (identifier.type === AST_NODE_TYPES.Identifier && isAssignTarget(context, identifier))
  );
}

function aliasOf(value: TSESTree.Node): TSESTree.VariableDeclarator | undefined {
  const chain = [value];
  for (const current of chain) {
    const parent = current.parent ?? undefined;
    if (
      parent?.type === AST_NODE_TYPES.LogicalExpression ||
      (parent?.type === AST_NODE_TYPES.ConditionalExpression && parent.test !== current)
    ) {
      chain.push(parent);
    }
  }
  const whole = chain.at(-1) ?? value;
  const holder = whole.parent ?? undefined;
  return holder?.type === AST_NODE_TYPES.VariableDeclarator &&
    holder.init === whole &&
    holder.id.type === AST_NODE_TYPES.Identifier &&
    holder.id.typeAnnotation === undefined
    ? holder
    : undefined;
}

function usesOpenKeys(context: Context, declarator: TSESTree.VariableDeclarator): boolean {
  const declarators = [declarator];
  for (const current of declarators) {
    for (const variable of context.sourceCode.getDeclaredVariables(current)) {
      for (const { identifier } of variable.references) {
        const node = identifier as TSESTree.Node;
        if (opensKeysAt(context, node)) {
          return true;
        }
        const alias = aliasOf(node);
        if (alias !== undefined && !declarators.includes(alias)) {
          declarators.push(alias);
        }
      }
    }
  }
  return false;
}

function dictionaryHolds(
  context: Context,
  declarator: TSESTree.VariableDeclarator,
  init: TSESTree.Expression,
): boolean {
  const exported = declarator.parent.parent.type === AST_NODE_TYPES.ExportNamedDeclaration;
  return !exported && hasWrittenKeys(init) && !usesOpenKeys(context, declarator);
}

function widened(
  context: Context,
  declarator: TSESTree.VariableDeclarator,
): WideningKind | undefined {
  const { id, init, parent } = declarator;
  const annotation = id.type === AST_NODE_TYPES.Identifier ? id.typeAnnotation : undefined;
  const kind = annotation && wideningKind(annotation.typeAnnotation);
  if (parent.kind !== 'const' || init === null || kind === undefined) {
    return undefined;
  }
  const holds =
    kind === 'dictionary'
      ? dictionaryHolds(context, declarator, init)
      : hasKnownType(context, init);
  return holds && !isNeededByUse(context, declarator) ? kind : undefined;
}

export const rule: TSESLint.RuleModule<MessageId, [], Docs> = {
  meta: {
    type: 'suggestion',
    docs: {
      description:
        'Do not widen a value whose type is known to unknown, object or an open dictionary',
      requiresTypeChecking: true,
    },
    schema: [],
    messages: {
      dictionary:
        '`{{name}}` is annotated `{{annotation}}`, an open dictionary, although every key is written here, so each read loses the known keys and value types. Drop the annotation and let TypeScript infer the type, or check the value with `satisfies {{annotation}}`. An exception fits only when keys are added later.',
      opaque:
        '`{{name}}` is annotated `{{annotation}}` although the type of its value is known, so every use needs a cast or a guard to get the type back. Drop the annotation and let TypeScript infer the type, or check the value with `satisfies` against the wider type. An exception fits only when the value is genuinely opaque to this code.',
      knownPredicate:
        '`{{argument}}` is already a `{{type}}`, so `{{predicate}}` checks a value whose type TypeScript knows. Call the `unknown` type predicate where the value arrives unparsed (a request body, `JSON.parse`, a message) and pass the typed value on from there.',
    },
  },
  create(context) {
    return {
      VariableDeclarator(node) {
        const kind = widened(context, node);
        if (
          kind !== undefined &&
          node.id.type === AST_NODE_TYPES.Identifier &&
          node.id.typeAnnotation
        ) {
          context.report({
            node: node.id.typeAnnotation,
            messageId: kind,
            data: {
              name: node.id.name,
              annotation: context.sourceCode.getText(node.id.typeAnnotation.typeAnnotation),
            },
          });
        }
      },
      CallExpression(node) {
        const found = knownPredicateCall(context, node);
        if (found !== undefined) {
          context.report({ node, messageId: 'knownPredicate', data: found });
        }
      },
    };
  },
};
