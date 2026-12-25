import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, nodeChildren } from '../typed/node-views.mts';
import { ancestorsOf } from '../analysis/ancestry/ancestry.mts';
import { depthFirst } from '../../../../../../shared/traversal.mts';
import { isFunction } from '../typed/syntax-views.mts';

const READ_NAME = /^(?:parse|read|load|scan|exec|spawn)(?:[A-Z]\w*)?$/u;
const MAPPERS = new Set(['map', 'flatMap']);

function calleeName(call: TSESTree.CallExpression): string | undefined {
  const { callee } = call;
  return callee.type === AST_NODE_TYPES.MemberExpression && !callee.computed
    ? nameOf(callee.property)
    : nameOf(callee);
}

function readCalls(root: TSESTree.Node): TSESTree.CallExpression[] {
  return [...depthFirst<TSESTree.Node>(root, nodeChildren)].filter(
    (node): node is TSESTree.CallExpression =>
      node.type === AST_NODE_TYPES.CallExpression && READ_NAME.test(calleeName(node) ?? ''),
  );
}

type PerFileParse = {
  readonly declarator: TSESTree.VariableDeclarator;
  readonly source: TSESTree.Identifier;
};

function mapperCall(declarator: TSESTree.VariableDeclarator): TSESTree.CallExpression | undefined {
  const { init } = declarator;
  return declarator.id.type === AST_NODE_TYPES.Identifier &&
    init?.type === AST_NODE_TYPES.CallExpression &&
    init.callee.type === AST_NODE_TYPES.MemberExpression &&
    MAPPERS.has(nameOf(init.callee.property) ?? '')
    ? init
    : undefined;
}

function perFileParse(declarator: TSESTree.VariableDeclarator): PerFileParse | undefined {
  const init = mapperCall(declarator);
  if (init?.callee.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  const [mapper] = init.arguments;
  const { object } = init.callee;
  return object.type === AST_NODE_TYPES.Identifier &&
    mapper !== undefined &&
    isFunction(mapper) &&
    readCalls(mapper.body).length > 0
    ? { declarator, source: object }
    : undefined;
}

function sameSourceRead(parse: PerFileParse, statement: TSESTree.Node): boolean {
  const { name } = parse.source;
  return readCalls(statement).some((call) =>
    call.arguments.some((argument) => nameOf(argument) === name),
  );
}

function usedAfter(
  references: readonly TSESLint.Scope.Reference[],
  declarator: TSESTree.VariableDeclarator,
  statement: TSESTree.Node,
): boolean {
  return references.some(
    (reference) =>
      reference.identifier !== declarator.id && reference.identifier.range[1] > statement.range[0],
  );
}

export const rule: TSESLint.RuleModule<'heldParse'> = {
  meta: {
    type: 'suggestion',
    docs: {
      description:
        'Disallow a whole-project list of per-file parses kept alive during a second whole-project read',
    },
    schema: [],
    messages: {
      heldParse:
        'This per-file parse is still reachable while the same file list is read or parsed again below, and the second read does not use it, so the two peaks add up. Move the parse and the facts taken from it into their own function and run the second read after it returns.',
    },
  },
  create(context) {
    return {
      VariableDeclarator(node) {
        const parse = perFileParse(node);
        const block = node.parent.parent;
        if (
          parse === undefined ||
          block.type !== AST_NODE_TYPES.BlockStatement ||
          !ancestorsOf(block).some((ancestor) => isFunction(ancestor))
        ) {
          return;
        }
        const references = context.sourceCode
          .getDeclaredVariables(node)
          .flatMap((variable) => variable.references);
        const later = block.body.filter((statement) => statement.range[0] > node.range[1]);
        if (
          later.some(
            (statement) =>
              sameSourceRead(parse, statement) && !usedAfter(references, node, statement),
          )
        ) {
          context.report({ node, messageId: 'heldParse' });
        }
      },
    };
  },
};
