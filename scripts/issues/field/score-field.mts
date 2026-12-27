export const SCORE_FIELD_ID = 51991372;
export const WRITES_PER_RUN = 100;
export const FAILURES_TO_STOP = 5;
const DECIMALS = 6;
const TOLERANCE = 0.5 / 10 ** DECIMALS;

export type FieldChange = {
  readonly number: number;
  readonly value: number | undefined;
};

type Scored = { readonly number: number; readonly score: number | undefined };

function entryScore(entry: unknown): number | undefined {
  if (typeof entry !== 'object' || entry === null) {
    return undefined;
  }
  const value: unknown = Reflect.get(entry, 'value');
  return Reflect.get(entry, 'issue_field_id') === SCORE_FIELD_ID ? Number(value) : undefined;
}

export function storedScore(values: unknown): number | undefined {
  const entries: unknown[] = Array.isArray(values) ? values : [];
  return entries.map(entryScore).find((score) => score !== undefined);
}

function changeFor(issue: Scored, stored: number | undefined): FieldChange | undefined {
  const value = issue.score === undefined ? undefined : Number(issue.score.toFixed(DECIMALS));
  const current =
    value === undefined
      ? stored === undefined
      : stored !== undefined && Math.abs(stored - value) < TOLERANCE;
  return current ? undefined : { number: issue.number, value };
}

export function fieldChanges(
  issues: readonly Scored[],
  stored: ReadonlyMap<number, number>,
): FieldChange[] {
  function rankOf(issue: Scored): number {
    return Math.max(issue.score ?? 0, stored.get(issue.number) ?? 0);
  }
  return [...issues]
    .sort((left, right) => rankOf(right) - rankOf(left))
    .flatMap((issue) => changeFor(issue, stored.get(issue.number)) ?? []);
}

export function scoreRequest(
  repository: string,
  { number, value }: FieldChange,
): { readonly args: readonly string[]; readonly input?: string } {
  const path = `repos/${repository}/issues/${String(number)}/issue-field-values`;
  if (value === undefined) {
    return { args: ['-X', 'DELETE', `${path}/${String(SCORE_FIELD_ID)}`] };
  }
  const body = { issue_field_values: [{ field_id: SCORE_FIELD_ID, value }] };
  return { args: ['-X', 'POST', path, '--input', '-'], input: JSON.stringify(body) };
}

export function writeScores(
  changes: readonly FieldChange[],
  write: (change: FieldChange) => void,
): number {
  const failures: string[] = [];
  let inARow = 0;
  let written = 0;
  for (const change of changes.slice(0, WRITES_PER_RUN)) {
    try {
      write(change);
      written += 1;
      inARow = 0;
    } catch (error) {
      failures.push(`#${String(change.number)}: ${String(error)}`);
      inARow += 1;
    }
    if (inARow === FAILURES_TO_STOP) {
      break;
    }
  }
  if (failures.length > 0) {
    throw new Error(
      `${String(failures.length)} score writes failed, ${String(written)} succeeded\n${failures.join('\n')}`,
    );
  }
  return written;
}
