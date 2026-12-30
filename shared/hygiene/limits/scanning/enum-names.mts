import { blankComments } from './scan.mts';
import type { Annotation } from '../fact-types.mts';
import { textOf } from '../../../values/readers.mts';

const ENUM = /\benum\s+(?:class\s+)?(\w+)/gu;

export function enumNames(source: string): string[] {
  return source.includes('enum')
    ? [...blankComments(source).matchAll(ENUM)].map((match) => textOf(match[1]))
    : [];
}

export function isEnumField(
  field: { readonly type: string; readonly annotations: readonly Annotation[] },
  enums: ReadonlySet<string>,
): boolean {
  const base = field.type.split('.').at(-1);
  return (
    (base !== undefined && enums.has(base)) ||
    field.annotations.some(({ name }) => name === 'Enumerated')
  );
}
