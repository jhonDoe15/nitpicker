import type { Rule } from 'eslint';
import { listOf } from '../../../../../shared/values/readers.mts';

type Edit = { readonly range: readonly [number, number]; readonly text: string };

type Suggestion = {
  readonly messageId: string;
  readonly edit: Edit;
  readonly data: Readonly<Record<string, string | number>> | undefined;
};

export type Offered = { readonly fix: Edit | undefined; readonly suggest: readonly Suggestion[] };

type Offer = Pick<Rule.ReportDescriptorOptions, 'fix' | 'suggest'>;

function editOf(cell: unknown): Edit | undefined {
  const [start, end, text] = listOf(cell);

  return typeof start === 'number' && typeof end === 'number' && typeof text === 'string'
    ? { range: [start, end], text }
    : undefined;
}

function dataOf(cell: unknown): Suggestion['data'] {
  if (typeof cell !== 'object' || cell === null || Array.isArray(cell)) {
    return undefined;
  }

  return Object.fromEntries(
    Object.entries(cell).filter(
      (entry): entry is [string, string | number] =>
        typeof entry[1] === 'string' || typeof entry[1] === 'number',
    ),
  );
}

function suggestionOf(cell: unknown): Suggestion[] {
  const [messageId, edit, data] = listOf(cell);
  const found = editOf(edit);

  return typeof messageId === 'string' && found !== undefined
    ? [{ messageId, edit: found, data: dataOf(data) }]
    : [];
}

export function offeredOf(fix: unknown, suggest: unknown): Offered {
  return { fix: editOf(fix), suggest: listOf(suggest).flatMap(suggestionOf) };
}

function replacing({ range, text }: Edit): Rule.ReportFixer {
  return (fixer) => fixer.replaceTextRange([range[0], range[1]], text);
}

export function offerOf({ fix, suggest }: Offered): Offer {
  return {
    ...(fix === undefined ? {} : { fix: replacing(fix) }),
    ...(suggest.length === 0
      ? {}
      : {
          suggest: suggest.map(({ messageId, edit, data }) =>
            messageId === '' && typeof data?.['desc'] === 'string'
              ? { desc: data['desc'], fix: replacing(edit) }
              : { messageId, ...(data === undefined ? {} : { data }), fix: replacing(edit) },
          ),
        }),
  };
}
