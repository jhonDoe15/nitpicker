import {
  indentOf as untypedIndentOf,
  leadingSpaces as untypedLeadingSpaces,
  majorityStep as untypedMajorityStep,
} from '../../../../shared/conventions/lines.mts';
import { measuredLineLength, UNBREAKABLE_LINE, withoutRawStrings } from './kotlin-line-length.mts';
import { COMMENT_LINE } from '../../../../shared/patterns/text-patterns.mts';

const indentOf: (line: string) => number = untypedIndentOf;
const leadingSpaces: (line: string) => number = untypedLeadingSpaces;
const majorityStep: (steps: number[]) => string | undefined = untypedMajorityStep;

const OPENS_BLOCK = /\{\s*(?:\/\/.*)?$/;
const OPENER = /\(\s*$/;
const STATEMENT_END = /[);]\s*$/;
const INNER_SKIP = /[({]\s*$|^\s*(?:\/\/|\/\*|\*|@)/;
const PROFILES = new Map([
  ['2 100', 'google'],
  ['2 120', 'none'],
  ['4 100', 'google'],
  ['4 120', 'palantir'],
]);

function continuation(lines: string[], index: number): string[] {
  const indent = indentOf(String(lines[index]));
  const end = lines.findIndex((other, at) => at > index && indentOf(other) <= indent);
  return lines.slice(index + 1, end === -1 ? lines.length : end);
}

function isWrappedCall(inner: string[]): boolean {
  return (
    inner.length > 0 &&
    STATEMENT_END.test(String(inner.at(-1))) &&
    inner.every((line) => indentOf(line) === indentOf(String(inner[0])) && !INNER_SKIP.test(line))
  );
}

function wrappedJoinLengths(lines: string[]): number[] {
  return lines.flatMap((line, index) => {
    const inner = OPENER.test(line) ? continuation(lines, index) : [];
    return isWrappedCall(inner)
      ? [line.trimEnd().length + inner.map((other) => other.trim()).join(' ').length]
      : [];
  });
}

export function javaLineLength(text: string): string | undefined {
  return measuredLineLength(text, {
    unbreakable: UNBREAKABLE_LINE,
    joinLengths: wrappedJoinLengths,
  });
}

function codeLines(text: string): string[] {
  return withoutRawStrings(text.split(/\r?\n/)).filter(
    (line) => line.trim().length > 0 && !COMMENT_LINE.test(line),
  );
}

function blockChildren(text: string): { previous: string; line: string }[] {
  const lines = codeLines(text);
  return lines.slice(1).flatMap((line, index) => {
    const previous = String(lines[index]);
    return OPENS_BLOCK.test(previous) ? [{ previous, line }] : [];
  });
}

function spaceSteps(children: { previous: string; line: string }[]): number[] {
  return children
    .filter(({ line }) => !line.startsWith('\t'))
    .map(({ previous, line }) => leadingSpaces(line) - leadingSpaces(previous));
}

export function indentationStep(text: string): string | undefined {
  return majorityStep(spaceSteps(blockChildren(text)));
}

export function javaIndentation(text: string): string | undefined {
  const children = blockChildren(text);
  const steps = spaceSteps(children);
  return children.length - steps.length > steps.length ? 'tab' : majorityStep(steps);
}

function wrappedLineLength(text: string): string | undefined {
  return measuredLineLength(text, {
    unbreakable: UNBREAKABLE_LINE,
    joinLengths: wrappedJoinLengths,
    wrappedOnly: true,
  });
}

export function formatterProfile(text: string): string | undefined {
  if (javaIndentation(text) === 'tab') {
    return 'none';
  }
  const width = wrappedLineLength(text);
  if (width === undefined) {
    return undefined;
  }
  return width === '140' ? 'none' : PROFILES.get(`${String(indentationStep(text))} ${width}`);
}
