import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isImport, type SourceCode } from '../../rules/typed/node-views.mts';
import { inserting, type FixPlan } from '../support/ranges.mts';

function isDirective(statement: TSESTree.Node): boolean {
  return statement.type === AST_NODE_TYPES.ExpressionStatement && statement.directive !== undefined;
}

function afterStatement(
  sourceCode: SourceCode,
  program: TSESTree.Program,
  { last, text }: { readonly last: TSESTree.Statement; readonly text: string },
): FixPlan | undefined {
  const trailing = sourceCode
    .getCommentsAfter(last)
    .some((comment) => comment.loc.start.line === last.loc.end.line);
  const prefix = program.body.slice(0, program.body.indexOf(last) + 1);
  if (trailing || !prefix.every((statement) => isImport(statement) || isDirective(statement))) {
    return undefined;
  }
  return inserting(last.range[1], `\n\n${text}`);
}

function beforeFirst(
  sourceCode: SourceCode,
  first: TSESTree.Node,
  text: string,
): FixPlan | undefined {
  const touching = sourceCode
    .getCommentsBefore(first)
    .some((comment) => comment.loc.end.line >= first.loc.start.line - 1);
  return touching ? undefined : inserting(first.range[0], `${text}\n\n`);
}

export function insertingAtModuleTop(
  sourceCode: SourceCode,
  program: TSESTree.Program,
  text: string,
): FixPlan | undefined {
  const last = program.body.findLast((statement) => isImport(statement) || isDirective(statement));
  if (last !== undefined) {
    return afterStatement(sourceCode, program, { last, text });
  }
  return program.body.slice(0, 1).map((first) => beforeFirst(sourceCode, first, text))[0];
}
