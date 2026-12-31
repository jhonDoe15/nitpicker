import { fieldOf, fieldsOf, numberOr, textOf } from '../../../../../shared/values/readers.mts';
import { NULLABLE_RETURN_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { findingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';
import type { ReviewFinding } from '../../kotlin/review-rules/typed/review-finding-types.mts';
import { reviewRows } from '../engine-rows/review-rows.mts';
import type { ReviewRow } from '../engine-rows/review-rows.mts';
import type { MainSourceOptions } from '../java-sources.mts';

const WHERE: ReadonlyMap<string, string> = new Map([
  ['return', 'returns `null` on line'],
  ['local', 'returns a local that is still `null` on some path, on line'],
  ['javadoc', 'documents that it may return `null`, on line'],
]);

type MessageParts = {
  readonly method: string;
  readonly where: string;
  readonly subject: string;
  readonly form: string;
  readonly value: string;
  readonly sure: boolean;
};

function nullableReturnMessage({
  method,
  where,
  subject,
  form,
  value,
  sure,
}: MessageParts): string {
  const verb = sure ? 'throws' : 'can throw';
  return (
    `\`${method}\` ${where}, and ${subject} is ${form} here without a null check, which ${verb} ` +
    `NullPointerException on that path; add \`if (${value} == null) return ...;\` or annotate the ` +
    `method \`@Nullable\` and handle it. If the caller knows from context that the value is set, ` +
    `add \`Objects.requireNonNull(${value}, "why")\` to document it.`
  );
}

export const NULLABLE_RETURN_ALLOWED = nullableReturnMessage({
  method: '<Owner>.<method>',
  where: 'can return `null`',
  subject: '`<value>`',
  form: 'dereferenced',
  value: '<value>',
  sure: true,
});

function originOf(origin: Readonly<Record<string, unknown>>): { where: string; sure: boolean } {
  const why = WHERE.get(textOf(origin['why']));
  if (why === undefined) {
    const checked = String(numberOr(origin['checked'], 0));
    const callers = String(numberOr(origin['callers'], 0));
    return { where: `is null-checked by ${checked} of its ${callers} callers`, sure: false };
  }
  const where = `${why} ${String(numberOr(origin['line'], 0))} of ${textOf(origin['file'])}`;
  return origin['peers'] === true
    ? { where: `${where}, and other callers check it`, sure: false }
    : { where, sure: true };
}

function messageOf(data: ReviewRow['data']): string {
  const method = textOf(data['name']);
  const variable = textOf(data['variable']);
  const passedTo = textOf(data['passedTo']);
  return nullableReturnMessage({
    ...originOf(fieldsOf(fieldOf(data, 'origin'))),
    method,
    subject: variable === '' ? `the result of \`${method}\`` : `\`${variable}\``,
    form:
      passedTo === '' ? textOf(data['form']) : `passed to \`${passedTo}\`, which dereferences it,`,
    value: variable === '' ? 'result' : variable,
  });
}

export function readNullableReturnFindings(
  projectRoot: string,
  options: MainSourceOptions,
  rows = reviewRows(projectRoot, options, [NULLABLE_RETURN_RULE]),
): ReviewFinding[] {
  const finding = findingFactory();
  return rows
    .filter(({ rule }) => rule === NULLABLE_RETURN_RULE)
    .map(({ rule, file, line, data }) => {
      const symbol = textOf(data['name']);
      const key = `${file}:${String(line)}:${symbol}`;
      return finding({ rule, file, line, symbol, key, message: messageOf(data) });
    });
}
