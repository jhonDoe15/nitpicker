import { existsSync, readFileSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { UNCOLLECTED_TESTS } from '../../catalog/rules/ids/ast-rule-ids.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';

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

function insideRoots(roots: readonly string[], file: string): string | undefined {
  const found = roots
    .map((root) => path.relative(root, file))
    .find((candidate) => !candidate.startsWith('..'));
  return found?.split(path.sep).join('/');
}

function deselectedEntries(reportRoot: string, projectRoot: string): Entry[] {
  const file = path.join(reportRoot, DESELECTED_REPORT);
  if (!existsSync(file)) {
    return [];
  }
  const roots = [realpathSync(projectRoot), path.resolve(projectRoot)];
  const lines = readFileSync(file, 'utf8')
    .split(/\r\n|\r|\n/u)
    .filter(Boolean);
  return lines.flatMap((text) => {
    const record: unknown = JSON.parse(text);
    const relative = insideRoots(roots, textOf(fieldOf(record, 'file')));
    return relative === undefined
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

function testKey(file: string, subject: string): string {
  return JSON.stringify([file, subject]);
}

export function withDeselectedTests(
  rulesReport: string,
  { reportRoot, projectRoot }: { readonly reportRoot: string; readonly projectRoot: string },
): string {
  const reported = parseJson(rulesReport);
  if (!Array.isArray(reported)) {
    throw new TypeError('The Python rules report is not a list of findings');
  }
  const known = new Set(
    listOf(reported)
      .filter((entry) => fieldOf(entry, 'rule') === UNCOLLECTED_TESTS)
      .map((entry) =>
        testKey(
          textOf(fieldOf(entry, 'path')),
          textOf(fieldOf(entry, 'subject')).replace(/ \([^()]*\)$/u, ''),
        ),
      ),
  );
  const added: Entry[] = [];
  for (const entry of deselectedEntries(reportRoot, projectRoot)) {
    const key = testKey(entry.path, entry.subject);
    const whole = testKey(entry.path, entry.subject.replace(/\[[\s\S]*$/u, ''));
    if (!(known.has(key) || known.has(whole))) {
      known.add(key);
      added.push({ ...entry, subject: `${entry.subject} (deselected)` });
    }
  }
  return JSON.stringify([...listOf(reported), ...added]);
}
