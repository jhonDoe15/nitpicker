import { fieldOf, isText, listOf } from '../../../shared/values/readers.mts';
import type { RecipeEdit, RecipeFix } from './fix-types.mts';

const TEXT_EDITS = new Set(['write', 'delete', 'untrack']);

function haveTexts(value: unknown, names: readonly string[]): boolean {
  return names.every((name) => isText(fieldOf(value, name)));
}

function isReplaceEdit(value: unknown): boolean {
  return (
    ['start', 'end'].every((name) => typeof fieldOf(value, name) === 'number') &&
    haveTexts(value, ['path', 'text'])
  );
}

function isFileEdit(value: unknown, type: string): boolean {
  return TEXT_EDITS.has(type) && haveTexts(value, type === 'write' ? ['path', 'text'] : ['path']);
}

function isRecipeEdit(value: unknown): value is RecipeEdit {
  const type = fieldOf(value, 'type');
  if (type === 'replace') {
    return isReplaceEdit(value);
  }
  if (type === 'move') {
    return haveTexts(value, ['from', 'to']);
  }
  return isText(type) && isFileEdit(value, type);
}

function isRecipeFix(value: unknown): value is RecipeFix {
  const finding = fieldOf(value, 'finding');
  const edits = fieldOf(value, 'edits');
  return (
    isText(fieldOf(finding, 'tool')) &&
    isText(fieldOf(finding, 'rule')) &&
    isText(fieldOf(finding, 'path')) &&
    typeof fieldOf(finding, 'line') === 'number' &&
    Array.isArray(edits) &&
    edits.every(isRecipeEdit)
  );
}

export function recipeFixesOf(value: unknown): RecipeFix[] {
  return listOf(value).map((fix) => {
    if (!isRecipeFix(fix)) {
      throw new TypeError(
        'A recipe helper returned a fix without a finding or with an unknown edit',
      );
    }
    return fix;
  });
}
