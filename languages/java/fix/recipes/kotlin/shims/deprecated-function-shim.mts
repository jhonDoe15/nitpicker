import { braceDepths, closingIndex } from '../../../../adapters/kotlin/scan/kotlin-source.mts';
import { renamePlan, shapeOf, squashed } from './function-rename.mts';
import type { Forwarded, Shape } from './function-rename.mts';
import type { PathEdit, Source } from './source-index.mts';
import { captured } from '../shared/captured.mts';

const REPLACE_WITH = /ReplaceWith\s*\(\s*(?:expression\s*=\s*)?"([^"\\]*)"\s*\)/u;
const FUNCTION = /^\s*(?:(?:public|internal|inline)\s+)*fun\s+(\w+)\s*\(/u;
const CALL = /^(\w+)\s*\(([^()]*)\)$/u;

function forwardsSame(shape: Shape, expression: string): boolean {
  const call = CALL.exec(expression.trim());
  const names = squashed(shape.names.join(','));
  return (
    call !== null &&
    captured(call, 1) === shape.target &&
    squashed(captured(call, 2)) === names &&
    squashed(shape.argumentText) === names
  );
}

function declared(source: Source, offset: number): Forwarded | undefined {
  const { code } = source.scanned;
  const open = code.indexOf('(', offset);
  const close = open === -1 ? -1 : closingIndex(code, open);
  const expression = REPLACE_WITH.exec(source.text.slice(offset, close + 1))?.[1] ?? '';
  const head = FUNCTION.exec(code.slice(close + 1));
  if (head === null) {
    return undefined;
  }
  const name = captured(head, 1);
  const shape = shapeOf(code, close + head[0].length);
  if (shape === undefined || shape.target === name || !forwardsSame(shape, expression)) {
    return undefined;
  }
  return {
    name,
    replacement: shape.target,
    start: offset,
    end: shape.end,
    parameters: shape.types,
  };
}

export function deprecatedFunctionPlan(
  sources: readonly Source[],
  source: Source,
  offset: number,
): readonly PathEdit[] | undefined {
  const forwarded =
    braceDepths(source.scanned.code)[offset] === 0 ? declared(source, offset) : undefined;
  return forwarded === undefined
    ? undefined
    : renamePlan({ sources, source, forwarded, mode: 'count' });
}
