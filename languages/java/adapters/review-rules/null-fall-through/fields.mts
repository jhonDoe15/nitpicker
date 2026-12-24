import { frameAt } from '../max-value-sums/source/source-file.mts';
import type { Frame, SourceFile } from '../max-value-sums/sum-types.mts';
import type { Token } from '../../reuse/jvm-reuse-types.mts';

const WRITERS = new Set([
  'append',
  'print',
  'println',
  'printf',
  'write',
  'add',
  'put',
  'log',
  'warn',
  'info',
  'error',
  'debug',
  'trace',
  'format',
]);
const NOT_TYPES = new Set(['return', 'else', 'new', 'throw', 'case', 'in', 'is', 'as']);

function isDeclaration(previous: Token): boolean {
  const typed = previous.kind === 'identifier' && !NOT_TYPES.has(previous.text);
  return typed || previous.text === '>' || previous.text === ']';
}

function declaredBefore(
  source: SourceFile,
  frame: Frame,
  { name, at }: { name: string; at: number },
): boolean {
  const { tokens } = source;
  return tokens
    .slice(frame.body.from - 1, at - 1)
    .some(
      (previous, offset) =>
        tokens[frame.body.from + offset]?.text === name && isDeclaration(previous),
    );
}

export function isField(source: SourceFile, { name, at }: { name: string; at: number }): boolean {
  const { tokens } = source;
  if (tokens[at - 1]?.text === '.' && tokens[at - 2]?.text === 'this') {
    return true;
  }
  const frame = frameAt(source, at);
  if (frame === undefined) {
    return false;
  }
  return !(
    frame.params.some((param) => param.name === name) || declaredBefore(source, frame, { name, at })
  );
}

export function initialises(calledNames: ReadonlySet<string>): boolean {
  return [...calledNames].some((name) => !WRITERS.has(name));
}
