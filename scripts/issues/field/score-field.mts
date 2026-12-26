export const SCORE_FIELD = 'Score';
export const WRITES_PER_RUN = 200;
const DECIMALS = 6;
const TOLERANCE = 0.5 / 10 ** DECIMALS;

export type StoredScore = { readonly fieldId: number; readonly value: number };

export type FieldChange = {
  readonly number: number;
  readonly fieldId: number;
  readonly value: number | undefined;
};

type Scored = { readonly number: number; readonly score: number | undefined };

function entryScore(entry: unknown): StoredScore | undefined {
  if (typeof entry !== 'object' || entry === null) {
    return undefined;
  }
  const fieldId: unknown = Reflect.get(entry, 'issue_field_id');
  const value: unknown = Reflect.get(entry, 'value');
  if (Reflect.get(entry, 'issue_field_name') !== SCORE_FIELD || typeof fieldId !== 'number') {
    return undefined;
  }
  return { fieldId, value: Number(value) };
}

export function storedScore(values: unknown): StoredScore | undefined {
  const entries: unknown[] = Array.isArray(values) ? values : [];
  return entries.map(entryScore).find((score) => score !== undefined);
}

function changeFor(
  issue: Scored,
  stored: StoredScore | undefined,
  fieldId: number,
): FieldChange | undefined {
  const value = issue.score === undefined ? undefined : Number(issue.score.toFixed(DECIMALS));
  if (value === undefined) {
    return stored === undefined ? undefined : { number: issue.number, fieldId, value };
  }
  const current = stored !== undefined && Math.abs(stored.value - value) < TOLERANCE;
  return current ? undefined : { number: issue.number, fieldId, value };
}

export function fieldChanges(
  issues: readonly Scored[],
  stored: ReadonlyMap<number, StoredScore>,
): FieldChange[] | undefined {
  const fieldId = stored.values().next().value?.fieldId;
  if (fieldId === undefined) {
    return undefined;
  }
  return [...issues]
    .sort((left, right) => (right.score ?? 0) - (left.score ?? 0))
    .flatMap((issue) => changeFor(issue, stored.get(issue.number), fieldId) ?? []);
}
