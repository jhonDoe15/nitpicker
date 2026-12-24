import { readFileSync } from 'node:fs';
import { z } from 'zod';

const TABLE = new URL('../../../../../../engine/src/equal_forms/typescript.json', import.meta.url);

const tableShape = z.object({
  pairs: z.array(
    z.object({
      id: z.string(),
      rule: z.string(),
      forms: z.array(z.object({ slow: z.string(), fast: z.string() })),
      where: z.record(z.string(), z.array(z.string())),
    }),
  ),
});

type Pair = z.infer<typeof tableShape>['pairs'][number];
type Form = Pair['forms'][number];

export type FormCase = { readonly pair: Pair; readonly form: Form };

export type BrokenCase = FormCase & { readonly hole: string; readonly condition: string };

export function readFormCases(): readonly FormCase[] {
  const { pairs } = tableShape.parse(JSON.parse(readFileSync(TABLE, 'utf8')));
  return pairs.flatMap((pair) => pair.forms.map((form) => ({ pair, form })));
}

export function brokenCasesOf({ pair, form }: FormCase): readonly BrokenCase[] {
  return Object.entries(pair.where).flatMap(([hole, conditions]) =>
    conditions.map((condition) => ({ pair, form, hole, condition })),
  );
}
