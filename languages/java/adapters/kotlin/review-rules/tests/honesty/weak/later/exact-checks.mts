import type { Span, TestScanned } from '../../../typed/discovery-types.mts';
import { enclosingOpen } from '../../../../../scan/kotlin-brackets.mts';
import { closeOf, escapeRegExp, trimmedEnd } from '../../../discovery/text-scan.mts';
import { groupOf } from '../../../typed/indexing.mts';

const EXACT_CHECK = new RegExp(
  [
    String.raw`(?<![\w.])assert(?:Equals|Same|ArrayEquals|ContentEquals|IterableEquals)\s*[(<]`,
    String.raw`\s(?:shouldBe|shouldContainExactly\w*|shouldContainOnly|shouldHaveSize)\s`,
    String.raw`\.(?:shouldBeEmpty|shouldContainExactly\w*|shouldHaveSize)\s*\(`,
    String.raw`(?<![\w.])assertTrue\s*\((?!.*(?:&&|\|\|)).*(?:==|\.equals\()`,
  ].join('|'),
  'u',
);
const EXACT_CHAINED = new RegExp(
  String.raw`(?<![\w.])assertThat\w*\s*[(<].*\.(?:isEqualTo|isEqualByComparingTo|isEqualToIgnoringCase|` +
    String.raw`isSameAs|containsExactly\w*|containsOnly|hasSize|isEmpty|hasValue)\s*\(`,
  'su',
);
const EXACT_LINK = new RegExp(
  String.raw`\.\s*(?:isEqualTo\w*|isEqualByComparingTo|isSameAs|isCloseTo|isNull|isEmpty|isBlank|isZero|` +
    String.raw`contains\w*|startsWith|endsWith|matches|isIn|isSubsetOf|hasValue\w*|hasSize|hasLineCount|` +
    String.raw`hasFieldOrPropertyWithValue|returns|hasMessage\w*|hasRootCauseMessage|hasCause\w*Of|` +
    String.raw`is(?:Exactly)?InstanceOf\w*|satisfies\w*|allSatisfy|anySatisfy|noneSatisfy|allMatch|` +
    String.raw`anyMatch|noneMatch|hasOnlyElementsOfTypes?)\s*[(<{]`,
  'u',
);
const STRING = /"(?:[^"\\]|\\.)*"/gu;
const ROOT_NAME = /^[A-Za-z_]\w*/u;
const ASSERTED = /^(?:\w+\.)*assertThat\w*\s*(?:<[^<>]*>\s*)?\((.+)\)$/su;
const BINDING = /^\s*(?:val|var)\s+(\w+)[^=]*=(.*)$/su;
const LOOP = /(?<![\w.])for\s*\(\s*(\w+)\s+in\s+([^)]*)/u;
const LAMBDA_PARAMETERS = /\{\s*([\w\s,:<>?.()]*?)->/gu;
const CALL_OPEN = /[(,]$/u;
const DERIVATION_HOPS = 2;

export function assertedSubject(receiver: string): string | undefined {
  return ASSERTED.exec(receiver)?.[1];
}

export function chainedExactly(receiver: string): boolean {
  return EXACT_LINK.test(receiver.replace(STRING, '""'));
}

function rootName(expression: string): string | undefined {
  return ROOT_NAME.exec(expression.replace(/^[\s!]+/u, ''))?.[0];
}

function wordOf(name: string): RegExp {
  return new RegExp(String.raw`(?<![\w.])${escapeRegExp(name)}(?!\w)`, 'u');
}

function statements(code: string): string[] {
  const joined: string[] = [];
  for (const line of code.split('\n')) {
    const last = joined.length - 1;
    const previous = joined[last];
    if (previous !== undefined && /^\s*(?:\.|\?\.)/u.test(line)) {
      joined[last] = `${previous} ${line.trim()}`;
    } else {
      joined.push(line);
    }
  }
  return joined;
}

function blockEnd(scanned: TestScanned, { start, end }: Span): number {
  const open = enclosingOpen(scanned.code, start);
  return open < 0 ? end : Math.min(end, closeOf(scanned, open));
}

function reassignedAt(scanned: TestScanned, { start, end }: Span, name: string): number {
  const pattern = new RegExp(String.raw`^[ \t]*${escapeRegExp(name)}\s*[-+*/]?=(?!=)`, 'gmu');
  const found = [...scanned.code.slice(start, end).matchAll(pattern)].find(
    ({ index }) => !CALL_OPEN.test(scanned.code.slice(0, trimmedEnd(scanned, start + index))),
  );
  return found === undefined ? end : start + found.index;
}

function withoutShadowing(scanned: TestScanned, { start, end }: Span, name: string): string {
  const text = scanned.code.slice(start, end);
  const shadowed = [...text.matchAll(LAMBDA_PARAMETERS)]
    .filter((match) => wordOf(name).test(groupOf(match, 1).replaceAll(/:[^,]*/gu, '')))
    .map((match) => ({ from: match.index, to: closeOf(scanned, start + match.index) - start }));
  return shadowed.reduce(
    (kept, { from, to }) =>
      kept.slice(0, from) + kept.slice(from, to).replaceAll(/[^\n]/gu, ' ') + kept.slice(to),
    text,
  );
}

function derivedNames(lines: string[], root: string): string[] {
  const names = [root];
  for (let hop = 0; hop < DERIVATION_HOPS; hop += 1) {
    for (const line of lines) {
      const match = BINDING.exec(line) ?? LOOP.exec(line);
      const [, name = '', value = ''] = match ?? [];
      if (
        name !== '' &&
        !names.includes(name) &&
        names.some((known) => wordOf(known).test(value))
      ) {
        names.push(name);
      }
    }
  }
  return names;
}

export function exactlyCheckedLater(
  scanned: TestScanned,
  later: Span,
  expression: string | undefined,
): boolean {
  const root = expression === undefined ? undefined : rootName(expression);
  if (root === undefined) {
    return false;
  }
  const block = { start: later.start, end: blockEnd(scanned, later) };
  const reach = { start: block.start, end: reassignedAt(scanned, block, root) };
  const lines = statements(withoutShadowing(scanned, reach, root));
  const uses = derivedNames(lines, root).map(wordOf);
  return lines.some((statement) => {
    const code = statement.replace(STRING, '""');
    return (
      (EXACT_CHECK.test(code) || EXACT_CHAINED.test(code)) && uses.some((use) => use.test(code))
    );
  });
}
