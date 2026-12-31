import { textOf } from '../../../../../shared/values/readers.mts';
import {
  PATTERN_TRANSLATION_RULE,
  EXPANDING_REPLACEMENT_RULE,
  UNESCAPED_HTML_RULE,
} from '../../../catalog/rules/review-rule-names.mts';
import { findingFactory } from '../../kotlin/review-rules/finding/review-finding.mts';
import type { ReviewFinding } from '../../kotlin/review-rules/typed/review-finding-types.mts';
import { type ReviewRow, reviewRows } from '../engine-rows/review-rows.mts';
import type { MainSourceOptions } from '../java-sources.mts';

const VALUE_LENGTH = 40;

function translationMessage({ kind, root }: { kind: string; root: string }): string {
  const target = kind === 'like' ? 'a SQL `LIKE` pattern' : 'a regular expression';
  const escape =
    kind === 'like'
      ? 'escape `%`, `_` and the escape character first and add an `ESCAPE` clause'
      : 'escape the value first (`Pattern.quote(value)` or `Regex.escape(value)`) and restore the wildcards from their escaped form';
  return (
    `\`${root}\` is turned into ${target} by \`replace\` calls that leave the target's metacharacters ` +
    `unescaped, so a \`.\`, \`$\` or \`%\` in it changes what matches: ${escape}, or tokenise the pattern and map each token.`
  );
}

function replacementMessage({ value, kotlin }: { value: string; kotlin: boolean }): string {
  const form = kotlin
    ? '`Regex.escapeReplacement(value)`, or the lambda overload `regex.replace(text) { value }`'
    : '`Matcher.quoteReplacement(value)`, or `String.replace(CharSequence, CharSequence)`, which is literal';
  return (
    `The replacement \`${value}\` is built at run time and read as a template: \`$1\`, \`\${name}\` and a backslash in it ` +
    `are expanded or throw instead of being inserted. Use ${form}.`
  );
}

function markupMessage({ value }: { value: string }): string {
  return (
    `The value \`${value}\` is put into an HTML string as it is, so a \`<\`, \`&\` or quote in it breaks the markup ` +
    'or injects a tag. Escape it first (`HtmlUtils.htmlEscape`, `StringEscapeUtils.escapeHtml4`, `Encode.forHtml`, ' +
    'Kotlin `kotlinx.html`), or build the page with a template engine that escapes.'
  );
}

type Worded = { readonly key: string; readonly symbol: string; readonly message: string };
type Wording = (row: ReviewRow) => Worded;

const WORDINGS: Readonly<Partial<Record<string, Wording>>> = {
  [PATTERN_TRANSLATION_RULE]({ data }) {
    const root = shownValue(data);
    const kind = textOf(data['kind']);
    return {
      key: `${ownerOf(data)}:${kind}:${root}`,
      symbol: root,
      message: translationMessage({ kind, root }),
    };
  },
  [EXPANDING_REPLACEMENT_RULE]({ data, kotlin }) {
    const value = shownValue(data);
    return {
      key: `${ownerOf(data)}:${textOf(data['call'])}:${value}`,
      symbol: value,
      message: replacementMessage({ value, kotlin }),
    };
  },
  [UNESCAPED_HTML_RULE]({ data }) {
    const value = shownValue(data);
    return { key: `${ownerOf(data)}:${value}`, symbol: value, message: markupMessage({ value }) };
  },
};

function shownValue(data: ReviewRow['data']): string {
  return textOf(data['name']).slice(0, VALUE_LENGTH);
}

function ownerOf(data: ReviewRow['data']): string {
  return typeof data['method'] === 'string' ? data['method'] : 'undefined';
}

export function readStringCallFindings(
  projectRoot: string,
  options: MainSourceOptions,
  rows = reviewRows(projectRoot, options, Object.keys(WORDINGS)),
): ReviewFinding[] {
  const finding = findingFactory();
  return rows.flatMap((row) => {
    const worded = WORDINGS[row.rule]?.(row);
    const { rule, file, line } = row;
    return worded === undefined
      ? []
      : [finding({ ...worded, rule, file, line, key: `${file}:${worded.key}` })];
  });
}

const PLACEHOLDER_VALUE = '<value>';

export const PATTERN_TRANSLATION_ALLOWED = translationMessage({
  kind: 'regex',
  root: PLACEHOLDER_VALUE,
});

export const EXPANDING_REPLACEMENT_ALLOWED = replacementMessage({
  value: PLACEHOLDER_VALUE,
  kotlin: false,
});

export const UNESCAPED_HTML_ALLOWED = markupMessage({ value: PLACEHOLDER_VALUE });
