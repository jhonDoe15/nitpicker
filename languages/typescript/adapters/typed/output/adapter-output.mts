import { realpathSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import type { Finding } from '../../static-checks/shared.mts';
import { withTypeScriptHint } from '../../hints/tool-failure-hint.mts';
import { withEngineNotices } from '../../../../../shared/engine/notices/notice-scope.mts';
import type { RunNote } from '../../../../../shared/values/findings.mts';
import {
  compactJsonLines,
  writePieces,
} from '../../../../../shared/report-output/pieces/json-pieces.mts';
import { compactMetricFindings as untypedCompactMetricFindings } from '../../../../../shared/report-output/metric-groups.mts';

const compactMetricFindings: (findings: readonly Finding[]) => readonly unknown[] =
  untypedCompactMetricFindings;

export function isInvokedModule(moduleUrl: string): boolean {
  const invokedPath = process.argv[1];
  return invokedPath !== undefined && moduleUrl === pathToFileURL(realpathSync(invokedPath)).href;
}

export type AdapterOutput = {
  readonly stdout: { write(text: string): unknown };
  readonly stderr: { write(text: string): unknown };
};

type AdapterRun = string | { readonly failurePrefix: string; readonly args: readonly string[] };

export async function writeAdapterFindings(
  adapter: AdapterRun,
  findingsOf: () => Promise<readonly Finding[]>,
  output: AdapterOutput,
): Promise<number> {
  return writeAdapterReport(adapter, async () => ({ findings: await findingsOf() }), output);
}

function analyzerNameOf(adapter: AdapterRun): string | undefined {
  const args = typeof adapter === 'string' ? [] : adapter.args;
  const index = args.indexOf('--analyzer-name');
  return index === -1 ? undefined : args[index + 1];
}

type AdapterReport = {
  readonly findings: readonly Finding[];
  readonly runNotes?: readonly RunNote[];
};

export async function writeAdapterReport(
  adapter: AdapterRun,
  reportOf: () => Promise<AdapterReport>,
  output: AdapterOutput,
): Promise<number> {
  try {
    const noticed = await withEngineNotices(reportOf, analyzerNameOf(adapter));
    const { value: report, failures } = noticed;
    const findings = compactMetricFindings([...report.findings, ...failures]);
    const runNotes = [...(report.runNotes ?? []), ...noticed.runNotes];
    writePieces(
      compactJsonLines({ ...report, findings, ...(runNotes.length === 0 ? {} : { runNotes }) }),
      (text) => output.stdout.write(text),
    );
    output.stdout.write('\n');
    return 0;
  } catch (failure) {
    const error = withTypeScriptHint(failure);
    const failurePrefix = typeof adapter === 'string' ? adapter : adapter.failurePrefix;
    output.stderr.write(`${failurePrefix}: ${error.message}\n`);
    return 2;
  }
}
