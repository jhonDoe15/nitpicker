import { typescriptApi } from '../../../../../adapters/typed/typescript-program.mts';
import { fieldOf, listOf, textOf } from '../../../../../../../shared/values/readers.mts';
import { depthFirst } from '../../../../../../../shared/traversal.mts';
import { nearDuplicateUnits } from '../units.mts';

const ts = typescriptApi();

export function unitsOf(text: string, file: string): ReturnType<typeof nearDuplicateUnits> {
  return nearDuplicateUnits(ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true), file);
}

function childrenOf(tree: unknown): unknown[] {
  return [...listOf(fieldOf(tree, 'children'))];
}

function labelOf(tree: unknown): string {
  const kind = String(fieldOf(tree, 'kind'));
  const value = fieldOf(tree, 'value');
  return value === undefined ? kind : `${kind}:${textOf(value)}`;
}

export function outline(tree: unknown): string[] {
  return Array.from(depthFirst(tree, childrenOf), labelOf);
}
