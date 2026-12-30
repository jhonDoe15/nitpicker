import { hash } from 'node:crypto';
import { entryKey } from '../../comparison/fingerprint.mts';
import { repositoryFindingPath, repositoryPath } from '../../git/paths.mts';
import type { ReportEntry } from '../../../../shared/values/findings.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';

type Issue = { readonly fingerprint: string; readonly [field: string]: unknown };

export const CODE_QUALITY_REPORT_FILE_NAME = 'codequality.json';

function toIssue(finding: ReportEntry, projectPath: string): Issue {
  return {
    description: finding.message,
    check_name: `${textOf(finding.tool)}/${textOf(finding.rule)}`,
    fingerprint: hash('sha256', `${repositoryPath(projectPath)}\n${entryKey(finding)}`),
    severity: finding.classification === 'enforceable' ? 'major' : 'info',
    location: {
      path: repositoryFindingPath(projectPath, textOf(finding.path)),
      lines: { begin: Math.max(Number(fieldOf(finding['location'], 'line') ?? 1), 1) },
    },
  };
}

export function* eachCodeQualityIssue(
  findings: Iterable<ReportEntry>,
  { projectPath = '.' }: { readonly projectPath?: string | undefined } = {},
): Generator<Issue> {
  const seen = new Set<string>();
  for (const finding of findings) {
    const issue = toIssue(finding, projectPath);
    if (!seen.has(issue.fingerprint)) {
      seen.add(issue.fingerprint);
      yield issue;
    }
  }
}
