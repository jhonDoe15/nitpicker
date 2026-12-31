import { textOf } from '../../../../../shared/values/readers.mts';
import { SELF_RECURSION_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { findingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';
import type { ReviewFinding } from '../../kotlin/review-rules/typed/review-finding-types.mts';
import { reviewRows } from '../engine-rows/review-rows.mts';
import type { MainSourceOptions } from '../java-sources.mts';

function selfMessage(name: string, kotlin: boolean): string {
  const worklist = kotlin
    ? "an `ArrayDeque` that each step adds the node's children to"
    : "a `Deque` or `List` that each step adds the node's children to";
  const flat = kotlin
    ? '`map`, `flatMap` or `fold`'
    : 'a stream with `map` or `flatMap`, or a loop';
  return (
    `\`${name}\` calls itself. Retry or poll: loop over attempt numbers. Tree walk (directories, AST, ` +
    `JSON): loop over a worklist, ${worklist}. Flat data: ${flat}. An exception fits only when the recursion is bounded and deliberate.`
  );
}

function mutualMessage(name: string, other: string): string {
  return (
    `\`${name}\` and \`${other}\` call each other. Replace the cycle with a loop over a worklist, ` +
    'or merge them into one function that loops. An exception fits only when the recursion is bounded and deliberate.'
  );
}

export function readSelfRecursionFindings(
  projectRoot: string,
  options: MainSourceOptions,
  rows = reviewRows(projectRoot, options, [SELF_RECURSION_RULE]),
): ReviewFinding[] {
  const finding = findingFactory();
  return rows
    .filter(({ rule }) => rule === SELF_RECURSION_RULE)
    .map(({ rule, file, kotlin, line, data }) => {
      const name = textOf(data['name']);
      const other = textOf(data['other']);
      return finding({
        rule,
        file,
        line,
        symbol: name,
        key: `${file}:${name}:${other}`,
        message: data['mutual'] === true ? mutualMessage(name, other) : selfMessage(name, kotlin),
      });
    });
}

export const SELF_RECURSION_ALLOWED = selfMessage('<function>', false);
