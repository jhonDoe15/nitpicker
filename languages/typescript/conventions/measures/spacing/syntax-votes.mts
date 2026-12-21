import type TypeScript from 'typescript';
import { type Boundary, boundaryBetween, shapeOf, type Statement } from './statement-shapes.mts';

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

function hasOwnLineComment(
  ts: typeof TypeScript,
  source: Source,
  previous: TypeScript.Statement,
  next: TypeScript.Statement,
): boolean {
  const previousEndLine = lineOf(source, previous.end);
  return (ts.getLeadingCommentRanges(source.text, next.pos) ?? []).some(
    ({ pos }) => pos < next.getStart(source) && lineOf(source, pos) > previousEndLine,
  );
}

function hasBlankLine(lines: readonly string[], from: number, to: number): boolean {
  return lines.slice(from, to - 1).some((line) => line.trim() === '');
}

export type Vote = { readonly boundary: Boundary; readonly blank: boolean };

type VoteContext = {
  readonly ts: typeof TypeScript;
  readonly source: Source;
  readonly lines: readonly string[];
  readonly topLevel: boolean;
};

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
    { topLevel, commented: hasOwnLineComment(ts, source, previous, next) },
  );
  return boundary === undefined
    ? undefined
    : { boundary, blank: hasBlankLine(lines, previousEnd, nextStart) };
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
    for (const [index, next] of statementsOf(ts, node).entries()) {
      const previous = statementsOf(ts, node)[index - 1];
      const vote = previous === undefined ? undefined : voteBetween(context, previous, next);
      if (vote !== undefined) {
        votes.push(vote);
      }
    }
  }
  return votes;
}
