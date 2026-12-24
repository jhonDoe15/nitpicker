import { messageOf } from '../../../../shared/values/readers.mts';
import type { Finding } from '../static-checks/shared.mts';
import { hash } from '../../../../shared/rules/finding-parts.mts';
import { formatAdvice } from '../../../../shared/messages/format/format-advice.mts';
import { formattingHunks } from './format-hunks.mts';
import { type Formatted, unparsedFileFinding } from './unparsed/unparsed-files.mts';

const PRETTIER_MESSAGE = `These lines are not formatted with Prettier. ${formatAdvice()}`;

type FormattedSource = {
  readonly tool: string;
  readonly relativePath: string;
  readonly source: string;
};

export function checkedFindings(checked: FormattedSource, result: Formatted): Finding[] {
  if (result.formatted === undefined) {
    return [unparsedFileFinding(checked.tool, checked.relativePath, result.reason)];
  }
  return result.formatted === checked.source ? [] : formattingFindings(checked, result.formatted);
}

function formattingFindings(
  { tool, relativePath, source }: FormattedSource,
  formatted: string,
): Finding[] {
  const seen = new Map<string, number>();
  return formattingHunks(source, formatted).map((hunk) => {
    const digest = hash(`${hunk.original}\0${hunk.formatted}`);
    const occurrence = seen.get(digest) ?? 0;
    seen.set(digest, occurrence + 1);
    return {
      tool,
      rule: 'prettier/prettier',
      path: relativePath,
      identity: `format-diff:${digest}${occurrence === 0 ? '' : `#${String(occurrence)}`}`,
      message: PRETTIER_MESSAGE,
      classification: 'enforceable',
      location: { line: hunk.line, endLine: hunk.line + Math.max(hunk.count, 1) - 1 },
    };
  });
}

export function configNotLoaded(tool: string, errors: readonly unknown[]): Finding[] {
  const [first] = errors;
  if (first === undefined) {
    return [];
  }
  const reason = messageOf(first).replace(/\n[^]*$/u, '');
  return [
    {
      tool,
      rule: 'prettier/config-not-loaded',
      path: '.',
      identity: 'config-not-loaded',
      message:
        `Prettier could not load the project's own config (${reason}), so the files it covers ` +
        "were checked without it. Install the package the config names where the project's " +
        'package.json can resolve it, or point the config at a file.',
      classification: 'descriptive',
    },
  ];
}
