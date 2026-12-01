import { enclosingOpen, splitArguments } from '../kotlin-brackets.mts';
import { literalAt } from '../kotlin-source.mts';
import { type LoopBody, loopBodies } from '../loops.mts';
import type { Ruled, Scanned } from '../typed/scan-shapes.mts';

const JAVA_CLASS = String.raw`[A-Za-z_][\w.]*::class\s*\.\s*(?:java|javaObjectType|javaPrimitiveType)`;
const LOOKUPS = [
  'getMethod',
  'getDeclaredMethod',
  'getField',
  'getDeclaredField',
  'getConstructor',
  'getDeclaredConstructor',
];
const CLASS_LOOKUP = new RegExp(
  String.raw`(?<![\w.])${JAVA_CLASS}\s*\.\s*(${LOOKUPS.join('|')})\s*\(`,
  'g',
);
const FOR_NAME = /(?<![\w.])(?:java\s*\.\s*lang\s*\.\s*)?Class\s*\.\s*(forName)\s*\(/g;
const CLASS_ARGUMENT = new RegExp(`^${JAVA_CLASS}$`);
const IN_PLACE_FOR = /\bin\s*(?:listOf|arrayOf|setOf|mutableListOf)\s*\(/;
const FOR_HEADER_END = /\bfor\s*$/;
const LOOKUP_NAME = /\w+\s*\($/;

function overLiteralList(code: string, bodyOpen: number): boolean {
  const headerClose = code.lastIndexOf(')', bodyOpen);
  const headerOpen = headerClose === -1 ? -1 : enclosingOpen(code, headerClose, '(');
  return (
    headerOpen !== -1 &&
    FOR_HEADER_END.test(code.slice(0, headerOpen)) &&
    IN_PLACE_FOR.test(code.slice(headerOpen + 1, headerClose))
  );
}

function isConstantArgument(scanned: Scanned, start: number, end: number): boolean {
  const argument = scanned.code.slice(start, end);
  const first = end - argument.trimStart().length;
  const literal = literalAt(scanned, first);
  if (literal !== undefined) {
    return !literal.template && scanned.code.slice(literal.end, end).trim() === '';
  }
  return CLASS_ARGUMENT.test(argument.trim());
}

function innermostLoop(loops: readonly LoopBody[], at: number): LoopBody | undefined {
  return loops
    .filter((loop) => loop.open < at && at < loop.close)
    .reduce<LoopBody | undefined>(
      (inner, loop) => (inner === undefined || loop.open > inner.open ? loop : inner),
      undefined,
    );
}

export function constantLookups(scanned: Scanned): Ruled[] {
  const { code } = scanned;
  const loops = loopBodies(code);
  const calls = [...code.matchAll(CLASS_LOOKUP), ...code.matchAll(FOR_NAME)];
  return calls.flatMap((match) => {
    const open = match.index + match[0].length - 1;
    const { parts } = splitArguments(code, open);
    const constant = parts.every(({ start, end }) => isConstantArgument(scanned, start, end));
    const expected = match[1] !== 'forName' || parts.length === 1;
    const innermost = innermostLoop(loops, match.index);
    const offset = match.index + match[0].search(LOOKUP_NAME);
    if (
      !constant ||
      !expected ||
      innermost === undefined ||
      overLiteralList(code, innermost.open)
    ) {
      return [];
    }
    return [{ rule: 'ConstantLookupInLoop', offset }];
  });
}
