import { afterEach } from 'vitest';
import type { IngestedFinding } from '../../typed/report/report-types.mts';
import { createFactsProjects } from './facts-projects.mts';

export type Files = Readonly<Record<string, string>>;
export type Options = { base?: Files; moves?: unknown };

export const MANAGE = 'import sys\n\nif __name__ == "__main__":\n    sys.exit(0)\n';

export function rows(
  findings: readonly { rule: string; path: string; identity: string }[],
): string[][] {
  return findings.map(({ rule, path, identity }) => [rule, path, identity]);
}

export function useFactsFindings(): (
  rule: string,
  files: Files,
  options?: Options,
) => IngestedFinding[] {
  const { factsOf, cleanup } = createFactsProjects();
  afterEach(cleanup);
  return (rule, files, options) =>
    factsOf(files, options)
      .findings()
      .filter((finding) => finding.rule === rule);
}
