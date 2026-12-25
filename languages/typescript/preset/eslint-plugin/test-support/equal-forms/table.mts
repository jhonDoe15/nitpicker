import table from '../../../../../../engine/src/equal_forms/typescript.json' with { type: 'json' };

type Form = { readonly slow: string; readonly fast: string };

type Pair = {
  readonly id: string;
  readonly rule: string;
  readonly forms: readonly Form[];
  readonly where: Readonly<Record<string, readonly string[] | undefined>>;
};

export type FormCase = { readonly pair: Pair; readonly form: Form };

export type BrokenCase = FormCase & { readonly hole: string; readonly condition: string };

export function readFormCases(): readonly FormCase[] {
  const pairs: readonly Pair[] = table.pairs;
  return pairs.flatMap((pair) => pair.forms.map((form) => ({ pair, form })));
}

export function brokenCasesOf({ pair, form }: FormCase): readonly BrokenCase[] {
  return Object.entries(pair.where).flatMap(([hole, conditions = []]) =>
    conditions.map((condition) => ({ pair, form, hole, condition })),
  );
}
