import { textOf } from '../../../../../shared/values/readers.mts';
import { SELF_RECURSION_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { ruleReader } from '../engine-rows/rule-reader.mts';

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

export const readSelfRecursionFindings = ruleReader(
  SELF_RECURSION_RULE,
  ({ file, kotlin, data }) => {
    const name = textOf(data['name']);
    const other = textOf(data['other']);
    return {
      symbol: name,
      key: `${file}:${name}:${other}`,
      message: data['mutual'] === true ? mutualMessage(name, other) : selfMessage(name, kotlin),
    };
  },
);

export const SELF_RECURSION_ALLOWED = selfMessage('<function>', false);
