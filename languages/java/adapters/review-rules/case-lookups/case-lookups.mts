import { textOf } from '../../../../../shared/values/readers.mts';
import { CASE_LOOKUP_RULE } from '../../../catalog/rules/review-rule-names.mts';
import type { MinedRule } from '../review-types.mts';

export const CASE_LOOKUP_EXCEPTION_RULE = `pmd/${CASE_LOOKUP_RULE}`;

type Lookup = {
  readonly original: boolean;
  readonly casing: string;
  readonly collection: string;
  readonly name: string;
};

function messageFor({ original, casing, collection, name }: Lookup, kotlin: boolean): string {
  const form = kotlin ? 'value.lowercase()' : 'value.toLowerCase(Locale.ROOT)';
  if (original) {
    return (
      `The key is ${casing}-cased but \`${collection}\` holds values ` +
      `in their original case, so any value that is not ` +
      `already ${casing}-case never matches. Normalize both sides where the collection is built (\`${form}\`), ` +
      'use a case-insensitive collection, or compare with `equalsIgnoreCase`.'
    );
  }
  return (
    `\`${collection}\` is filled with the ${casing}-cased \`${name}\` but looked up with \`${name}\` as written, ` +
    'so a value with other capitals misses. Normalize the key on both sides.'
  );
}

export const caseLookupRule: MinedRule = {
  id: CASE_LOOKUP_RULE,
  message: (data, kotlin) =>
    messageFor(
      {
        original: data['kind'] === 'original',
        casing: textOf(data['casing']),
        collection: textOf(data['collection']),
        name: textOf(data['lookedUp']),
      },
      kotlin,
    ),
};

export const CASE_LOOKUP_ALLOWED = messageFor(
  { original: true, casing: 'lower', collection: '<names>', name: '' },
  false,
);
