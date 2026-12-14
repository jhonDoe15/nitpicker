type PmdFinding = { readonly tool: string; readonly rule: string; readonly path: string };

/** Drops the PMD findings of `rule` that the project check clears; the check reads sources, so it is
 * built only when the project root is known and a finding has the rule. */
export function dropClearedPmdFindings<Finding extends PmdFinding>(
  findings: Finding[],
  {
    rule,
    projectRoot,
    clearedIn,
  }: {
    rule: string;
    projectRoot: string | undefined;
    clearedIn: (projectRoot: string) => (finding: Finding) => boolean;
  },
): Finding[] {
  if (projectRoot === undefined || !findings.some((finding) => finding.rule === rule)) {
    return findings;
  }
  const cleared = clearedIn(projectRoot);
  return findings.filter(
    (finding) => finding.tool !== 'pmd' || finding.rule !== rule || !cleared(finding),
  );
}
