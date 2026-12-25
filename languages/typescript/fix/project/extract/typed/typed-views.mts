import type { ReplaceEdit } from '../../typed/project-types.mts';
import type { Extracted } from './extract-types.mts';

function withWidened(edits: readonly ReplaceEdit[], widened: readonly ReplaceEdit[]): Extracted {
  const same = edits.every((edit, index) => edit.text === widened[index]?.text);
  return same ? { edits } : { edits, widened };
}

export { withWidened };
