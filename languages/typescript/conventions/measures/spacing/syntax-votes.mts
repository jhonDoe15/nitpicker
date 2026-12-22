import type TypeScript from 'typescript';
import { boundaryBetween, shapeOf, type Statement } from './statement-shapes.mts';
import {
  hasBlankLine,
  type Boundary,
} from '../../../../../shared/conventions/spacing/spacing-boundary.mts';

type Source = TypeScript.SourceFile;

function statementsOf(
  ts: typeof TypeScript,
  node: TypeScript.Node,
): readonly TypeScript.Statement[] {
  if (ts.isBlock(node) || ts.isSourceFile(node)) {
    return node.statements;
  }
  return ts.isCaseOrDefaultClause(node) ? node.statements : [];
}

function lineOf(source: Source, position: number): number {
  return source.getLineAndCharacterOfPosition(position).line + 1;
}

function statementView(
  ts: typeof TypeScript,
  source: Source,
  node: TypeScript.Statement,
): Statement {
  const shape = shapeOf(ts, node);
  const name =
    ts.isFunctionDeclaration(node) && node.name !== undefined ? node.name.text : undefined;
  return {
    shape,
    name,
    multiline: lineOf(source, node.getStart(source)) !== lineOf(source, node.end),
  };
}

type VoteContext = {
  readonly ts: typeof TypeScript;
  readonly source: Source;
  readonly lines: readonly string[];
  readonly topLevel: boolean;
};

function hasOwnLineComment(
  { ts, source }: Pick<VoteContext, 'ts' | 'source'>,
  previous: TypeScript.Statement,
  next: TypeScript.Statement,
): boolean {
  const previousEndLine = lineOf(source, previous.end);
  return (ts.getLeadingCommentRanges(source.text, next.pos) ?? []).some(
    ({ pos }) => pos < next.getStart(source) && lineOf(source, pos) > previousEndLine,
  );
}

export type Vote = { readonly boundary: Boundary; readonly blank: boolean };

function voteBetween(
  { ts, source, lines, topLevel }: VoteContext,
  previous: TypeScript.Statement,
  next: TypeScript.Statement,
): Vote | undefined {
  const previousEnd = lineOf(source, previous.end);
  const nextStart = lineOf(source, next.getStart(source));
  if (nextStart === previousEnd) {
    return undefined;
  }
  const boundary = boundaryBetween(
    statementView(ts, source, previous),
    statementView(ts, source, next),
    { topLevel, commented: hasOwnLineComment({ ts, source }, previous, next) },
  );
  return boundary === undefined
    ? undefined
    : { boundary, blank: hasBlankLine(lines, previousEnd, nextStart) };
}

function votesOf(context: VoteContext, node: TypeScript.Node): readonly Vote[] {
  const statements = statementsOf(context.ts, node);
  return statements.flatMap((next, index) => {
    const previous = statements[index - 1];
    const vote = previous === undefined ? undefined : voteBetween(context, previous, next);
    return vote === undefined ? [] : [vote];
  });
}

export function spacingVotes(
  ts: typeof TypeScript,
  source: Source,
  lines: readonly string[],
): Vote[] {
  const votes: Vote[] = [];
  const nodes: TypeScript.Node[] = [source];
  for (const node of nodes) {
    ts.forEachChild(node, (child) => {
      nodes.push(child);
    });
    const context = { ts, source, lines, topLevel: ts.isSourceFile(node) };
    for (const vote of votesOf(context, node)) {
      votes.push(vote);
    }
  }
  return votes;
}
