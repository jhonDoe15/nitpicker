import { REPEATED_STRING_LITERAL } from '../../../../catalog/kotlin/rules/source-rule-names.mts';
import {
  DISCRIMINANT_KEYS,
  MAXIMUM_USES,
  MINIMUM_LENGTH,
  TRANSLATION_CALLS,
  isIdiomaticText,
} from '../../../../../../shared/literals/repeated-literal-exemptions.mts';
import { braceDepths, closingIndex, lineStart } from '../kotlin-source.mts';
import type { Scanned, Literal, Messaged, Range, Subjected } from '../typed/scan-shapes.mts';

type NamedContext = {
  code: string;
  mask: Uint8Array;
  literalsByEnd: ReadonlyMap<number, Literal>;
};

const SHOWN_LENGTH = 30;
const BEFORE_WINDOW = 300;
const AFTER_WINDOW = 100;
const LABEL_WINDOW = 2000;
const ALPHANUMERIC = /[A-Za-z0-9]/;
const ANNOTATION = /(?<![\w`])@(?:[A-Za-z_]\w*:)?[A-Za-z_][\w.]*\s*\(/g;
const WHEN_SUBJECT = /\bwhen\s*\(/g;
const WHEN_BODY = /\s*\{/y;
const MARKS = /->|;/g;
const DISCRIMINANTS = new Set(DISCRIMINANT_KEYS);
const TRANSLATION_NAMES = TRANSLATION_CALLS.map((name) => name.replaceAll('$', String.raw`\$`));
const TRANSLATION_KEY = new RegExp(
  String.raw`(?<![\w$])(?:${TRANSLATION_NAMES.join('|')})\s*\(\s*(?:\w+\s*=\s*)?$`,
);
const NAMED_ARGUMENT = /[(,]\s*\w+\s*=\s*$/;
const PAIR_KEY = /^\s+to\s/;
const PAIR_VALUE = /\bto\s+$/;
const DISCRIMINANT_NAMES = DISCRIMINANT_KEYS.join('|');
const COMPARED_TO_DISCRIMINANT_BEFORE = new RegExp(
  String.raw`\.\s*(?:${DISCRIMINANT_NAMES})\s*[!=]=+\s*$`,
);
const COMPARED_TO_DISCRIMINANT_AFTER = new RegExp(
  String.raw`^\s*[!=]=+\s*(?:[\w$]+\s*\??\.\s*)+(?:${DISCRIMINANT_NAMES})(?![\w$])`,
);
const SUBSCRIPT_OPEN = /[\w)\]]\s*\[\s*$/;
const SUBSCRIPT_CLOSE = /^\s*\]/;
const ADVICE =
  'Name it once as a constant (`private const val NAME = "..."`) and use the constant.';

function repeatedMessage(subject: string): string {
  return `${subject} is repeated three times or more in the file. ${ADVICE}`;
}

const REPEATED_STRING_MESSAGE = repeatedMessage('A string');

function annotationRanges(code: string): Range[] {
  return [...code.matchAll(ANNOTATION)].map(({ index, 0: text }) => ({
    from: index,
    to: closingIndex(code, index + text.length - 1),
  }));
}

function whenBodies(code: string): number[] {
  return [...code.matchAll(WHEN_SUBJECT)].flatMap(({ index, 0: text }) => {
    WHEN_BODY.lastIndex = closingIndex(code, index + text.length - 1) + 1;
    const open = WHEN_BODY.exec(code);
    return open === null ? [] : [WHEN_BODY.lastIndex - 1];
  });
}

function continuedLabelStart(code: string, start: number, floor: number): number {
  if (start <= floor || code[start - 1] !== '\n') {
    return start;
  }
  const lines = code
    .slice(Math.max(floor, start - LABEL_WINDOW), start)
    .split('\n')
    .slice(0, -1);
  let continued = start;
  for (const line of lines.toReversed()) {
    if (!line.trimEnd().endsWith(',')) {
      break;
    }
    continued -= line.length + 1;
  }
  return continued;
}

function branchLabels(code: string, depths: Int32Array, open: number): Range[] {
  const bodyDepth = depths[open + 1];
  const marks = [...code.slice(open, closingIndex(code, open)).matchAll(MARKS)]
    .map(({ index, 0: text }) => ({ at: open + index, text }))
    .filter(({ at }) => depths[at] === bodyDepth);
  let floor = open + 1;
  return marks.flatMap(({ at, text }) => {
    if (text === ';') {
      floor = at + 1;
      return [];
    }
    const from = continuedLabelStart(code, Math.max(lineStart(code, at), floor), floor);
    floor = at + 2;
    return [{ from, to: at }];
  });
}

function labelRanges(code: string): Range[] {
  const depths = braceDepths(code);
  return whenBodies(code).flatMap((open) => branchLabels(code, depths, open));
}

function exemptMask(code: string): Uint8Array {
  const mask = new Uint8Array(code.length + 1);
  for (const { from, to } of [...annotationRanges(code), ...labelRanges(code)]) {
    mask.fill(1, from, to + 1);
  }
  return mask;
}

function isDiscriminantValue(
  before: string,
  windowStart: number,
  literalsByEnd: ReadonlyMap<number, Literal>,
): boolean {
  const pair = PAIR_VALUE.exec(before);
  if (pair === null) {
    return false;
  }
  const keyEnd = windowStart + before.slice(0, pair.index).trimEnd().length;
  const key = literalsByEnd.get(keyEnd)?.text;
  return key !== undefined && DISCRIMINANTS.has(key);
}

function isNamedForm(literal: Literal, { code, mask, literalsByEnd }: NamedContext): boolean {
  if (mask[literal.start] === 1) {
    return true;
  }
  const windowStart = Math.max(0, literal.start - BEFORE_WINDOW);
  const before = code.slice(windowStart, literal.start);
  const after = code.slice(literal.end, literal.end + AFTER_WINDOW);
  return (
    TRANSLATION_KEY.test(before) ||
    NAMED_ARGUMENT.test(before) ||
    PAIR_KEY.test(after) ||
    (SUBSCRIPT_OPEN.test(before) && SUBSCRIPT_CLOSE.test(after)) ||
    isDiscriminantValue(before, windowStart, literalsByEnd) ||
    comparedToDiscriminant(before, after)
  );
}

function comparedToDiscriminant(before: string, after: string): boolean {
  return COMPARED_TO_DISCRIMINANT_BEFORE.test(before) || COMPARED_TO_DISCRIMINANT_AFTER.test(after);
}

function isCountable({ text, template }: Literal): boolean {
  return (
    !template && text.length >= MINIMUM_LENGTH && ALPHANUMERIC.test(text) && !isIdiomaticText(text)
  );
}

function shown(text: string): string {
  const oneLine = text.replaceAll(/\s+/g, ' ');
  const characters = Array.from(oneLine);
  return characters.length > SHOWN_LENGTH
    ? `${characters.slice(0, SHOWN_LENGTH).join('')}...`
    : oneLine;
}

export function repeatedStringLiterals(scanned: Scanned): (Subjected & Messaged)[] {
  const code = scanned.contextCode;
  const context = {
    code,
    mask: exemptMask(code),
    literalsByEnd: new Map(scanned.literals.map((literal) => [literal.end, literal])),
  };
  const uses = new Map<string, Literal[]>();
  for (const literal of scanned.literals) {
    if (isCountable(literal) && !isNamedForm(literal, context)) {
      const sameText = uses.get(literal.text) ?? [];
      sameText.push(literal);
      uses.set(literal.text, sameText);
    }
  }
  return [...uses.entries()].flatMap(([text, literals]) =>
    literals.slice(MAXIMUM_USES).map((literal): Subjected & Messaged => ({
      rule: REPEATED_STRING_LITERAL,
      offset: literal.start,
      subject: text,
      message: repeatedMessage(`The string "${shown(text)}"`),
    })),
  );
}

export const kotlinSourceRules = {
  messages: { [REPEATED_STRING_LITERAL]: REPEATED_STRING_MESSAGE },
  main: [repeatedStringLiterals],
};
