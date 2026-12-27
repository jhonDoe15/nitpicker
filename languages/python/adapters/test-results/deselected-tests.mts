import { existsSync, readFileSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { UNCOLLECTED_TESTS } from '../../catalog/rules/ids/ast-rule-ids.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';

const DESELECTED_REPORT = 'deselected-tests.jsonl';
const REPORT_VARIABLE = 'NITPICKER_DESELECTED_REPORT';

type Entry = {
  readonly rule: string;
  readonly path: string;
  readonly subject: string;
  readonly line: number;
};

export function deselectedReportEnvironment({
  reportRoot,
}: {
  readonly reportRoot: string;
}): Record<string, string> {
  return { [REPORT_VARIABLE]: path.join(reportRoot, DESELECTED_REPORT) };
}

function deselectedEntries(reportRoot: string, projectRoot: string): Entry[] {
  const file = path.join(reportRoot, DESELECTED_REPORT);
  if (!existsSync(file)) {
    return [];
  }
  const root = realpathSync(projectRoot);
  const lines = readFileSync(file, 'utf8').split('\n').filter(Boolean);
  return lines.flatMap((text) => {
    const record: unknown = JSON.parse(text);
    const relative = path
      .relative(root, textOf(fieldOf(record, 'file')))
      .split(path.sep)
      .join('/');
    return relative.startsWith('..')
      ? []
      : [
          {
            rule: UNCOLLECTED_TESTS,
            path: relative,
            subject: textOf(fieldOf(record, 'test')),
            line: Number(fieldOf(record, 'line')),
          },
        ];
  });
}

export function withDeselectedTests(
  rulesReport: string,
  { reportRoot, projectRoot }: { readonly reportRoot: string; readonly projectRoot: string },
): string {
  const reported: Entry[] = JSON.parse(rulesReport);
  const known = new Set(
    reported
      .filter(({ rule }) => rule === UNCOLLECTED_TESTS)
      .map((entry) => `${entry.path}::${entry.subject.replace(/ \([^()]*\)$/u, '')}`),
  );
  const added: Entry[] = [];
  for (const entry of deselectedEntries(reportRoot, projectRoot)) {
    const key = `${entry.path}::${entry.subject}`;
    if (!known.has(key)) {
      known.add(key);
      added.push({ ...entry, subject: `${entry.subject} (deselected)` });
    }
  }
  return JSON.stringify([...reported, ...added]);
}
