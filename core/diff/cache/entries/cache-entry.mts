import { compactMetricFindings } from '../../../../shared/report-output/metric-groups.mts';

export function cacheEntryText(
  key: string,
  {
    findings: parsed,
    moduleImports,
    runNotes,
  }: {
    readonly findings: readonly unknown[];
    readonly moduleImports?: unknown;
    readonly runNotes?: unknown;
  },
): string {
  const findings = compactMetricFindings(parsed);
  const entry = {
    key,
    findings,
    ...(moduleImports === undefined ? {} : { moduleImports }),
    ...(runNotes === undefined ? {} : { runNotes }),
  };
  return `${JSON.stringify(entry)}\n`;
}
