import { compactMetricFindings as untypedCompactMetricFindings } from '../../../../shared/report-output/metric-groups.mts';

const compactMetricFindings: (findings: readonly unknown[]) => readonly unknown[] =
  untypedCompactMetricFindings;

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
