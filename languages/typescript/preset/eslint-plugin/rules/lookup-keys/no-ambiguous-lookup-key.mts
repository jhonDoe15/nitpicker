import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { resolveConstant } from '../analysis/constant-resolution.mts';
import { filledWithoutJoinedKeys } from './filled-keys.mts';
import { compositeParts } from './key-shapes.mts';
import { isPathKey } from './path-keys.mts';
import { hasStringIndex, partKind, receiverTypeName } from './part-types.mts';

const MAP_METHODS = new Set(['set', 'get', 'has', 'delete']);
const SET_METHODS = new Set(['add', 'has', 'delete']);
const LOOKUP_METHODS = new Set(['get', 'has', 'delete']);
const MIN_STRING_PARTS = 2;
const GENERATED = /Date\.now|Math\.random|randomUUID|randomBytes|nanoid|uuid/iu;
const MAP_TYPES = new Set(['Map', 'WeakMap']);

type Docs = { readonly requiresTypeChecking: boolean };

function isKeyedCall(
  context: Parameters<typeof receiverTypeName>[0],
  node: TSESTree.CallExpression,
): boolean {
  const { callee } = node;
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    callee.property.type !== AST_NODE_TYPES.Identifier
  ) {
    return false;
  }
  const type = receiverTypeName(context, callee.object);
  const method = callee.property.name;
  return (
    (type !== undefined && MAP_TYPES.has(type) && MAP_METHODS.has(method)) ||
    (type === 'Set' && SET_METHODS.has(method))
  );
}

function isStoredPath(
  context: Parameters<typeof isPathKey>[0],
  { callee }: TSESTree.CallExpression,
  key: TSESTree.Node,
): boolean {
  return callee.type === AST_NODE_TYPES.MemberExpression && isPathKey(context, callee.object, key);
}

function isForeignLookup(
  context: Parameters<typeof filledWithoutJoinedKeys>[0],
  { callee }: TSESTree.CallExpression,
): boolean {
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    LOOKUP_METHODS.has(callee.property.name) &&
    filledWithoutJoinedKeys(context, callee.object)
  );
}

export const rule: TSESLint.RuleModule<'ambiguousKey', [], Docs> = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Disallow lookup keys joined from runtime strings with a delimiter the parts can contain',
      requiresTypeChecking: true,
    },
    schema: [],
    messages: {
      ambiguousKey:
        'This key joins runtime values with a delimiter, so `"a-b"` and `"c"` collide with `"a"` and `"b-c"` ' +
        '(one entry overwrites or answers for another), and an object part becomes `[object Object]`. Key ' +
        'it with `JSON.stringify([a, b])`, a nested `Map`, or parts that are encoded so the delimiter cannot ' +
        'appear in them. Numbers, ids that cannot hold the delimiter and enum or literal-union parts are ' +
        'fine.',
    },
  },
  create(context) {
    function check(key: TSESTree.Node | undefined): void {
      const source = key === undefined ? undefined : resolveConstant(context, key);
      const parts =
        key === undefined ||
        source === undefined ||
        GENERATED.test(context.sourceCode.getText(source))
          ? undefined
          : compositeParts(context, key);
      const kinds = (parts ?? []).map((part) => partKind(context, part));
      const strings = kinds.filter((kind) => kind === 'string').length;
      if (key !== undefined && (kinds.includes('object') || strings >= MIN_STRING_PARTS)) {
        context.report({ node: key, messageId: 'ambiguousKey' });
      }
    }

    return {
      CallExpression(node: TSESTree.CallExpression) {
        const [key] = node.arguments;
        if (
          key !== undefined &&
          key.type !== AST_NODE_TYPES.SpreadElement &&
          isKeyedCall(context, node) &&
          !isForeignLookup(context, node) &&
          !isStoredPath(context, node, key)
        ) {
          check(key);
        }
      },
      AssignmentExpression(node: TSESTree.AssignmentExpression) {
        const { left } = node;
        if (
          left.type === AST_NODE_TYPES.MemberExpression &&
          left.computed &&
          hasStringIndex(context, left.object)
        ) {
          check(left.property);
        }
      },
    };
  },
};
