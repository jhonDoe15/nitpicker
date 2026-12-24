import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, resolveConstant, stringValue } from '../../analysis/constant-resolution.mts';

type Context = Readonly<TSESLint.RuleContext<'moving', []>>;

const IMAGE_ID = /^[\da-f]{12,}$/iu;
const MOCKS = /(?:vi|jest)\.mock\((['"])testcontainers\1/u;
const UNTAGGED = /^([a-zA-Z0-9.-]+(:\d+)?\/)?([a-z0-9._-]+\/)*[a-z][a-z0-9._-]*$/u;

function moves(name: string): boolean {
  return (
    !name.includes('@') &&
    !name.startsWith('localhost/') &&
    !IMAGE_ID.test(name) &&
    (name.endsWith(':latest') || UNTAGGED.test(name))
  );
}

function fromLibrary(source: string): boolean {
  return source === 'testcontainers' || source.startsWith('@testcontainers/');
}

function isContainer(context: Context, callee: TSESTree.Node | null): boolean {
  if (callee?.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const definition = findVariable(context, callee, callee.name)?.defs[0];
  return (
    definition?.type === 'ImportBinding' &&
    definition.node.type === AST_NODE_TYPES.ImportSpecifier &&
    definition.node.imported.type === AST_NODE_TYPES.Identifier &&
    definition.node.imported.name.endsWith('Container') &&
    definition.parent.type === AST_NODE_TYPES.ImportDeclaration &&
    fromLibrary(definition.parent.source.value)
  );
}

function superClassOf(node: TSESTree.Node): TSESTree.Node | null {
  let current: TSESTree.Node | undefined = node.parent;
  while (current) {
    if (
      current.type === AST_NODE_TYPES.ClassDeclaration ||
      current.type === AST_NODE_TYPES.ClassExpression
    ) {
      return current.superClass;
    }
    current = current.parent;
  }
  return null;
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
    const built = new Set<string>();
    const found: { readonly argument: TSESTree.Node; readonly name: string }[] = [];
    function textOf(node: TSESTree.Node): string | undefined {
      return stringValue(resolveConstant(context, node));
    }
    function recordBuild(node: TSESTree.CallExpression): void {
      const [first] = node.arguments;
      const { callee } = node;
      if (
        first &&
        context.sourceCode.text.includes('fromDockerfile') &&
        callee.type === AST_NODE_TYPES.MemberExpression &&
        callee.property.type === AST_NODE_TYPES.Identifier &&
        callee.property.name === 'build'
      ) {
        const name = textOf(first);
        if (name !== undefined) {
          built.add(name);
        }
      }
    }
    function check(callee: TSESTree.Node | null, args: TSESTree.CallExpressionArgument[]): void {
      const [argument, ...others] = args;
      if (!argument || others.length > 0 || !isContainer(context, callee)) {
        return;
      }
      const name = textOf(argument);
      if (name !== undefined && moves(name)) {
        found.push({ argument, name });
      }
    }
    return {
      NewExpression(node) {
        check(node.callee, node.arguments);
      },
      CallExpression(node) {
        recordBuild(node);
        if (node.callee.type === AST_NODE_TYPES.Super) {
          check(superClassOf(node), node.arguments);
        }
      },
      'Program:exit'() {
        for (const { argument, name } of found) {
          if (!built.has(name)) {
            context.report({ node: argument, messageId: 'moving' });
          }
        }
      },
    };
  },
};
