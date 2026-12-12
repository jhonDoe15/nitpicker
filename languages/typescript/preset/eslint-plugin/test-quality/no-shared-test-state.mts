import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { callbackOwner, enclosingFunction, isSuiteCall } from './test-calls.mts';
import { depthFirst, isNode, objectChildren } from '../rules/typed/node-views.mts';

const RESET_HOOKS = new Set(['beforeEach', 'afterEach']);
const MOCK_OBJECTS = new Set(['jest', 'vi']);
const MOCK_METHODS = new Set(['mock', 'doMock', 'unstable_mockModule', 'hoisted']);

function calleeParts(callee: TSESTree.Node): readonly [string | undefined, string | undefined] {
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return [undefined, callee.name];
  }
  if (callee.type !== AST_NODE_TYPES.MemberExpression || callee.computed) {
    return [undefined, undefined];
  }
  const object = callee.object.type === AST_NODE_TYPES.Identifier ? callee.object.name : undefined;
  const property =
    callee.property.type === AST_NODE_TYPES.Identifier ? callee.property.name : undefined;
  return [object, property];
}

function namesIn(
  nodes: readonly TSESTree.Node[],
  pick: (node: TSESTree.Node) => string | undefined,
): string[] {
  const names: string[] = [];
  for (const start of nodes) {
    for (const current of depthFirst<object>(start, objectChildren)) {
      const name = isNode(current) ? pick(current) : undefined;
      if (name !== undefined) {
        names.push(name);
      }
    }
  }
  return names;
}

function assignedName(node: TSESTree.Node): string | undefined {
  return node.type === AST_NODE_TYPES.AssignmentExpression &&
    node.operator === '=' &&
    node.left.type === AST_NODE_TYPES.Identifier
    ? node.left.name
    : undefined;
}

function isNameOnly(node: TSESTree.Identifier): boolean {
  const { parent } = node;
  return (
    (parent.type === AST_NODE_TYPES.MemberExpression &&
      parent.property === node &&
      !parent.computed) ||
    (parent.type === AST_NODE_TYPES.Property &&
      parent.key === node &&
      !parent.computed &&
      !parent.shorthand)
  );
}

function identifierName(node: TSESTree.Node): string | undefined {
  return node.type === AST_NODE_TYPES.Identifier && !isNameOnly(node) ? node.name : undefined;
}

function resetNames(call: TSESTree.CallExpression): string[] {
  const [object, property] = calleeParts(call.callee);
  if (property !== undefined && RESET_HOOKS.has(property)) {
    return namesIn(call.arguments, assignedName);
  }
  if (
    object !== undefined &&
    MOCK_OBJECTS.has(object) &&
    property !== undefined &&
    MOCK_METHODS.has(property)
  ) {
    return namesIn(call.arguments, identifierName);
  }
  return [];
}

function declaresSharedState(declaration: TSESTree.VariableDeclaration): boolean {
  if (declaration.kind !== 'let') {
    return false;
  }
  const owner = enclosingFunction(declaration);
  if (owner === undefined) {
    return true;
  }
  const call = callbackOwner(owner);
  return (
    call !== undefined && isSuiteCall(call) && 'body' in owner && owner.body === declaration.parent
  );
}

function isTopLevelOrSuiteLevel(declaration: TSESTree.VariableDeclaration): boolean {
  const parent = declaration.parent;
  return (
    parent.type === AST_NODE_TYPES.Program ||
    parent.type === AST_NODE_TYPES.ExportNamedDeclaration ||
    (parent.type === AST_NODE_TYPES.BlockStatement && declaresSharedState(declaration))
  );
}

export const rule: TSESLint.RuleModule<'sharedState'> = {
  meta: {
    type: 'problem',
    docs: { description: 'Ban initialised let state shared by the tests of a file' },
    schema: [],
    messages: {
      sharedState:
        'Shared mutable state makes tests depend on their order. Keep `{{name}}` inside the test, or declare it without a value and set it in `beforeEach`.',
    },
  },
  create(context) {
    const reset = new Set<string>();
    const candidates: { readonly node: TSESTree.VariableDeclarator; readonly name: string }[] = [];
    return {
      CallExpression(node) {
        for (const name of resetNames(node)) {
          reset.add(name);
        }
      },
      VariableDeclaration(node) {
        if (node.kind !== 'let' || !isTopLevelOrSuiteLevel(node)) {
          return;
        }
        for (const declarator of node.declarations) {
          if (declarator.init !== null && declarator.id.type === AST_NODE_TYPES.Identifier) {
            candidates.push({ node: declarator, name: declarator.id.name });
          }
        }
      },
      'Program:exit'() {
        for (const { node, name } of candidates) {
          if (!reset.has(name)) {
            context.report({ node, messageId: 'sharedState', data: { name } });
          }
        }
      },
    };
  },
};
