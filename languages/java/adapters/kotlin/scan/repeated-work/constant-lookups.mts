import { enclosingOpen, splitArguments } from '../kotlin-brackets.mts';
import { literalAt } from '../kotlin-source.mts';
import { loopBodies } from '../loops.mts';
import type { Ruled, Scanned } from '../typed/scan-shapes.mts';

const CLASS_LOOKUP =
  /(?<![\w.])[A-Za-z_][\w.]*::class\s*\.\s*(?:java|javaObjectType|javaPrimitiveType)\s*\.\s*(getMethod|getDeclaredMethod|getField|getDeclaredField|getConstructor|getDeclaredConstructor)\s*\(/g;
const FOR_NAME = /(?<![\w.])(?:java\s*\.\s*lang\s*\.\s*)?Class\s*\.\s*(forName)\s*\(/g;
const CLASS_ARGUMENT = /^[A-Za-z_][\w.]*::class\s*\.\s*(?:java|javaObjectType|javaPrimitiveType)$/;
const IN_PLACE_FOR = /\bin\s*(?:listOf|arrayOf|setOf|mutableListOf)\s*\(/;
const FOR_HEADER_END = /\bfor\s*$/;

// A loop over a collection written in place runs a handful of times, so it is not worth a finding.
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
  const first = start + (/^\s*/.exec(scanned.code.slice(start, end))?.[0].length ?? 0);
  const literal = literalAt(scanned, first);
  if (literal !== undefined) {
    return !literal.template && scanned.code.slice(literal.end, end).trim() === '';
  }
  return CLASS_ARGUMENT.test(scanned.code.slice(start, end).trim());
}

export function constantLookups(scanned: Scanned): Ruled[] {
  const { code } = scanned;
  const loops = loopBodies(code);
  const calls = [...code.matchAll(CLASS_LOOKUP), ...code.matchAll(FOR_NAME)];
  return calls.flatMap((match) => {
    const open = match.index + match[0].length - 1;
    const { parts } = splitArguments(code, open);
    const constant = parts.every(({ start, end }) => isConstantArgument(scanned, start, end));
    const expected = match[1] === 'forName' ? parts.length === 1 : true;
    const inside = loops.filter((loop) => loop.open < match.index && match.index < loop.close);
    const innermost = inside.toSorted((a, b) => b.open - a.open)[0];
    const offset = match.index + match[0].indexOf(match[1] ?? '');
    if (!constant || !expected || innermost === undefined || overLiteralList(code, innermost.open)) {
      return [];
    }
    return [{ rule: 'ConstantLookupInLoop', offset }];
  });
}
