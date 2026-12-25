import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { memberName, outerOf, someNode } from '../../collections/costly-forms/repeated-runs.mts';
import type { SourceCode } from '../../typed/node-views.mts';
import { ancestorsOf, contains } from '../../analysis/ancestry/ancestry.mts';
import { unwrapped } from '../../typed/syntax-views.mts';
import { readsName } from '../early-exits/early-guards.mts';
import { isFsRead } from '../early-exits/pure-work.mts';
import { isFsCall } from '../repeated-calls/call-shapes.mts';
import { pushLoopFiller, readAllInit } from './filled-lists.mts';

function forEachPass(parent: TSESTree.MemberExpression): TSESTree.Node | undefined {
  const call = outerOf(parent).parent;
  return call?.type === AST_NODE_TYPES.CallExpression &&
    call.parent.type === AST_NODE_TYPES.ExpressionStatement &&
    memberName(parent) === 'forEach' &&
    call.arguments.length === 1
    ? call.arguments[0]
    : undefined;
}

function singlePass(use: TSESTree.Node): TSESTree.Node | undefined {
  const outer = outerOf(use);
  const { parent } = outer;
  if (parent?.type === AST_NODE_TYPES.ForOfStatement && parent.right === outer) {
    return parent.body;
  }
  return parent?.type === AST_NODE_TYPES.MemberExpression && parent.object === outer
    ? forEachPass(parent)
    : undefined;
}

const WRITES = /^(?:append|copy|cp|move|mv|output|remove|rename|rm|truncate|unlink|write)/u;

function writesFiles(sourceCode: SourceCode, pass: TSESTree.Node): boolean {
  return someNode(pass, (node) => {
    if (node.type !== AST_NODE_TYPES.CallExpression) {
      return false;
    }
    const callee = unwrapped(node.callee);
    const name = callee.type === AST_NODE_TYPES.Identifier ? callee.name : memberName(callee);
    return (
      WRITES.test(String(name)) || (isFsCall(sourceCode, callee) && !isFsRead(sourceCode, callee))
    );
  });
}

const REPEATS = new Set<string>([
  AST_NODE_TYPES.ForOfStatement,
  AST_NODE_TYPES.ForInStatement,
  AST_NODE_TYPES.ForStatement,
  AST_NODE_TYPES.WhileStatement,
  AST_NODE_TYPES.DoWhileStatement,
  AST_NODE_TYPES.FunctionDeclaration,
  AST_NODE_TYPES.FunctionExpression,
  AST_NODE_TYPES.ArrowFunctionExpression,
]);

function repeatedAgain(use: TSESTree.Node, declarator: TSESTree.Node): boolean {
  return ancestorsOf(use).some(
    (ancestor) =>
      REPEATS.has(ancestor.type) &&
      !contains(ancestor, declarator) &&
      !(ancestor.type === AST_NODE_TYPES.ForOfStatement && contains(ancestor.right, use)),
  );
}

type NamedDeclarator = TSESTree.VariableDeclarator & { readonly id: TSESTree.Identifier };

function filledBy(
  sourceCode: SourceCode,
  { id, parent }: NamedDeclarator,
  initial: TSESTree.Node,
): TSESTree.ForOfStatement | undefined {
  if (initial.type !== AST_NODE_TYPES.ArrayExpression || initial.elements.length > 0) {
    return undefined;
  }
  const statements: readonly TSESTree.Node[] =
    'body' in parent.parent && Array.isArray(parent.parent.body) ? parent.parent.body : [];
  return pushLoopFiller(sourceCode, statements[statements.indexOf(parent) + 1], id.name);
}

function soleUse(
  sourceCode: SourceCode,
  declarator: NamedDeclarator,
  filler: TSESTree.Node | undefined,
): TSESTree.Node | undefined {
  const uses = sourceCode
    .getDeclaredVariables(declarator)
    .flatMap((variable) => variable.references)
    .filter(
      (reference) =>
        !reference.init && (filler === undefined || !contains(filler, reference.identifier)),
    );
  return uses.length === 1 ? uses[0]?.identifier : undefined;
}

function isOnlyPass(
  sourceCode: SourceCode,
  declarator: NamedDeclarator,
  use: TSESTree.Node,
): boolean {
  const pass = singlePass(use);
  return (
    pass !== undefined &&
    !readsName(pass, declarator.id.name) &&
    !writesFiles(sourceCode, pass) &&
    !repeatedAgain(use, declarator)
  );
}

function readsAllFirst(sourceCode: SourceCode, declarator: NamedDeclarator, init: TSESTree.Node) {
  const filler = filledBy(sourceCode, declarator, unwrapped(init));
  if (filler === undefined && !readAllInit(sourceCode, init)) {
    return false;
  }
  const use = soleUse(sourceCode, declarator, filler);
  return use !== undefined && isOnlyPass(sourceCode, declarator, use);
}

function isNamed(declarator: TSESTree.VariableDeclarator): declarator is NamedDeclarator {
  return declarator.id.type === AST_NODE_TYPES.Identifier;
}

export const rule: TSESLint.RuleModule<'readAll'> = {
  meta: {
    type: 'suggestion',
    docs: {
      description: 'Disallow reading every input into memory before a single pass over them',
    },
    schema: [],
    messages: {
      readAll:
        'Every input is read into `{{name}}` before the one pass over it, so all of them sit in memory at once and peak memory grows with the number of inputs. Read and handle one input at a time (read, handle and drop each in one loop), use a bounded pool for parallel reads, or keep only what the pass needs from each input.',
    },
  },
  create(context) {
    const { sourceCode } = context;
    return {
      VariableDeclarator(declarator) {
        const { init, parent } = declarator;
        if (!isNamed(declarator) || init === null || parent.kind !== 'const') {
          return;
        }
        if (readsAllFirst(sourceCode, declarator, init)) {
          const data = { name: declarator.id.name };
          context.report({ node: declarator, messageId: 'readAll', data });
        }
      },
    };
  },
};
