import type { TSESTree } from '@typescript-eslint/utils';
import { boundaryBetween } from './statement-kinds.mts';
import {
  hasBlankLine,
  type Boundary,
} from '../../../../../../shared/conventions/spacing/spacing-boundary.mts';

export type SpacingSite = {
  readonly next: TSESTree.Node;
  readonly boundary: Boundary;
  readonly blank: boolean;
  readonly lineStart: number;
};

export type SpacingSource = {
  readonly lines: readonly string[];
  readonly comments: readonly TSESTree.Comment[];
};

function firstOwnLine(
  { comments }: SpacingSource,
  previous: TSESTree.Node,
  next: TSESTree.Node,
): TSESTree.Node | TSESTree.Comment {
  const between = comments.find(
    (comment) =>
      comment.range[0] >= previous.range[1] &&
      comment.range[1] <= next.range[0] &&
      comment.loc.start.line > previous.loc.end.line,
  );
  return between ?? next;
}

export function spacingSites(
  source: SpacingSource,
  statements: readonly TSESTree.Node[],
  topLevel: boolean,
): SpacingSite[] {
  return statements.flatMap((next, index): SpacingSite[] => {
    const previous = index === 0 ? undefined : statements[index - 1];
    if (previous === undefined || next.loc.start.line === previous.loc.end.line) {
      return [];
    }
    const first = firstOwnLine(source, previous, next);
    const boundary = boundaryBetween(previous, next, { topLevel, commented: first !== next });
    if (boundary === undefined) {
      return [];
    }
    const blank = hasBlankLine(source.lines, previous.loc.end.line, next.loc.start.line);
    return [{ next, boundary, blank, lineStart: first.range[0] - first.loc.start.column }];
  });
}
