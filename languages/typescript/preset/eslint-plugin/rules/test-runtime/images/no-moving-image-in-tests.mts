import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, resolveConstant, stringValue } from '../../analysis/constant-resolution.mts';
import { isNode } from '../../typed/node-views.mts';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { PUBLISHED_IMAGES } from './published-images.mts';

type Context = Readonly<TSESLint.RuleContext<'moving', []>>;

const MOCKS = /(?:vi|jest)\.mock\((['"])testcontainers\1/u;

function unpinned(name: string): boolean {
  const short = name.replace(/^docker\.io\/(library\/)?/u, '').replace(/:latest$/u, '');
  return PUBLISHED_IMAGES.has(short);
}

function fromLibrary(source: string): boolean {
  return source === 'testcontainers' || source.startsWith('@testcontainers/');
}

function importsContainer({ imported, parent }: TSESTree.ImportSpecifier): boolean {
  return (
    imported.type === AST_NODE_TYPES.Identifier &&
    imported.name.endsWith('Container') &&
    parent.type === AST_NODE_TYPES.ImportDeclaration &&
    fromLibrary(parent.source.value)
  );
}

function isContainer(context: Context, callee: TSESTree.Node | undefined): boolean {
  if (callee?.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const definition = findVariable(context, callee, callee.name)?.defs[0];
  return (
    definition?.type === TSESLint.Scope.DefinitionType.ImportBinding &&
    definition.node.type === AST_NODE_TYPES.ImportSpecifier &&
    importsContainer(definition.node)
  );
}

function superClassOf(node: TSESTree.Node): TSESTree.Node | undefined {
  const owner = ancestorsOf(node).find(
    (ancestor) =>
      ancestor.type === AST_NODE_TYPES.ClassDeclaration ||
      ancestor.type === AST_NODE_TYPES.ClassExpression,
  );
  return isNode(owner?.superClass) ? owner.superClass : undefined;
}

export const rule: TSESLint.RuleModule<'moving'> = {
  meta: {
    type: 'problem',
    docs: { description: 'Pin the version of a container image that a test starts' },
    schema: [],
    messages: {
      moving:
        'This test starts a container image with no fixed version: the name has no tag or ends in :latest, so the registry decides which version runs, and the same commit starts passing or failing when a new one is published. Name the version you test against, such as postgres:17.2, or pin the digest.',
    },
  },
  create(context) {
    if (MOCKS.test(context.sourceCode.text)) {
      return {};
    }
    function textOf(node: TSESTree.Node): string | undefined {
      return stringValue(resolveConstant(context, node));
    }
    function check(
      callee: TSESTree.Node | undefined,
      args: TSESTree.CallExpressionArgument[],
    ): void {
      const [argument, ...others] = args;
      if (!argument || others.length > 0 || !isContainer(context, callee)) {
        return;
      }
      const name = textOf(argument);
      if (name !== undefined && unpinned(name)) {
        context.report({ node: argument, messageId: 'moving' });
      }
    }
    return {
      NewExpression(node) {
        check(node.callee, node.arguments);
      },
      CallExpression(node) {
        if (node.callee.type === AST_NODE_TYPES.Super) {
          check(superClassOf(node), node.arguments);
        }
      },
    };
  },
};
