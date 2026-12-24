import { term } from '../../../logic/terms.mts';
import type { Term } from '../../../logic/typed/term-types.mts';
import { present } from '../../tree/nodes.mts';
import type { TreeNode } from '../../tree/tree-types.mts';

export const LITERAL_KIND = 'literal';

const RADIX_FORMS: readonly (readonly [RegExp, string])[] = [
  [/^0x(?<digits>[\da-f]+)l?$/u, '0x'],
  [/^0b(?<digits>[01]+)l?$/u, '0b'],
  [/^0o?(?<digits>[0-7]+)l?$/u, '0o'],
  [/^(?<digits>\d+)l?$/u, ''],
];
const FLOAT_SUFFIX = /[fd]$/u;
const SINGLE_FLOAT = /f$/u;

function integerValue(text: string): number | undefined {
  const [form, prefix] = RADIX_FORMS.find(([pattern]) => pattern.test(text)) ?? [];
  if (form === undefined) {
    return undefined;
  }
  const value = BigInt(`${String(prefix)}${present(form.exec(text)?.groups?.['digits'])}`);
  return value <= BigInt(Number.MAX_SAFE_INTEGER) ? Number(value) : Number.NaN;
}

function numberValue(text: string): number {
  const value = integerValue(text) ?? Number(text.replace(FLOAT_SUFFIX, ''));
  return SINGLE_FLOAT.test(text) && Math.fround(value) !== value ? Number.NaN : value;
}

export function literalTerm(node: TreeNode): Term | undefined {
  if (node.bits !== undefined) {
    return term(LITERAL_KIND, node.value);
  }
  if (node.literal === 'number') {
    const value = numberValue(present(node.value));
    return Number.isFinite(value) ? term(LITERAL_KIND, String(value)) : undefined;
  }
  if (node.literal === 'boolean' || node.literal === 'null') {
    return term(LITERAL_KIND, node.value);
  }
  return term(LITERAL_KIND, JSON.stringify(`${node.literal ?? ''}:${String(node.value)}`));
}
