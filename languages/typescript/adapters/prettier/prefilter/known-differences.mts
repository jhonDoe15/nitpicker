import { indentOf } from '../../../conventions/layout-measures.mts';

const UNION_LINE = /^\s*\| /u;
const HAS_UNION_LINE = /^\s*\| /mu;
const MAY_HOLD_JSX = /(?:sx|js)$/u;
const TRAILING_COMMENT = / \/\/.*$/u;
const OTHER_TYPE_FORM = /\(infer |^\s*> extends \w+\.|&\n\s*\/[*/]/mu;
const INNER_JSX_OR_CAST = /^(?!(?:const|let|var|export)\b)[^=\n]* = <|\*\/ \(/mu;

function joinsWithin(lines: readonly string[], start: number, width: number): boolean {
  const indent = indentOf(lines[start] ?? '');
  const rest = lines.slice(start);
  const after = rest.findIndex((line) => !UNION_LINE.test(line) || indentOf(line) !== indent);
  const members = after === -1 ? rest : rest.slice(0, after);
  const lengths = members.map((line) => line.trim().replace(TRAILING_COMMENT, '').length + 1);
  const length = lengths.reduce((sum, item) => sum + item, indent);
  const isMultiLine = indentOf(rest[members.length] ?? '') > indent;
  const joined = length - '| '.length - 1;
  return !isMultiLine && joined <= width;
}

function hasShortUnion(text: string, width: number): boolean {
  const lines = HAS_UNION_LINE.test(text) ? text.split('\n') : [];
  return lines.some(
    (line, index) =>
      UNION_LINE.test(line) &&
      !UNION_LINE.test(lines[index - 1] ?? '') &&
      indentOf(lines[index - 1] ?? '') <= indentOf(line) &&
      joinsWithin(lines, index, width),
  );
}

/** Whether oxfmt keeps a form in this script that Prettier prints another way, so only Prettier can judge it. */
export function isPrintedApart(file: string, text: string, width: number): boolean {
  return (
    hasShortUnion(text, width) ||
    OTHER_TYPE_FORM.test(text) ||
    (MAY_HOLD_JSX.test(file) && INNER_JSX_OR_CAST.test(text))
  );
}
