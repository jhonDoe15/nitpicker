import { readFileSync, realpathSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

type Row = {
  readonly script: string;
  processes: number;
  tasks: number;
  cpuMs: number;
  wallMs: number;
  peakRssMb: number;
};

const MS_PER_SECOND = 1000;

function numberIn(record: Record<string, unknown>, key: string): number {
  const value = record[key];
  return typeof value === 'number' && Number.isFinite(value) ? value : 0;
}

function recordOf(line: string): Record<string, unknown> | undefined {
  if (line.trim() === '') {
    return undefined;
  }
  const value: unknown = JSON.parse(line);
  return typeof value === 'object' && value !== null && !Array.isArray(value)
    ? Object.fromEntries(Object.entries(value))
    : undefined;
}

export function summarize(text: string): readonly Row[] {
  const rows = new Map<string, Row>();
  for (const record of text.split('\n').map(recordOf)) {
    if (record === undefined || typeof record['script'] !== 'string') {
      continue;
    }
    const script = record['script'];
    const row = rows.get(script) ?? {
      script,
      processes: 0,
      tasks: 0,
      cpuMs: 0,
      wallMs: 0,
      peakRssMb: 0,
    };
    row.processes += 1;
    row.tasks += numberIn(record, 'tasks');
    row.cpuMs += numberIn(record, 'userCpuMs') + numberIn(record, 'systemCpuMs');
    row.wallMs += numberIn(record, 'wallMs');
    row.peakRssMb = Math.max(row.peakRssMb, numberIn(record, 'peakRssMb'));
    rows.set(script, row);
  }
  return [...rows.values()].toSorted(
    (left, right) => right.cpuMs - left.cpuMs || left.script.localeCompare(right.script),
  );
}

function seconds(ms: number): string {
  return (ms / MS_PER_SECOND).toFixed(1);
}

export function summaryTable(rows: readonly Row[]): string {
  const total = rows.reduce((sum, row) => sum + row.cpuMs, 0);
  const lines = [
    '| Script | Processes | Tasks | CPU-s | CPU-s each | Peak RSS MB |',
    '| --- | ---: | ---: | ---: | ---: | ---: |',
    ...rows.map(
      (row) =>
        `| ${row.script} | ${String(row.processes)} | ${String(row.tasks)} | ${seconds(row.cpuMs)} | ` +
        `${(row.cpuMs / MS_PER_SECOND / row.processes).toFixed(2)} | ${String(row.peakRssMb)} |`,
    ),
    `| **all Node processes** | ${String(rows.reduce((sum, row) => sum + row.processes, 0))} | | ` +
      `**${seconds(total)}** | | |`,
  ];
  return `${lines.join('\n')}\n`;
}

if (process.argv[1] && import.meta.url === pathToFileURL(realpathSync(process.argv[1])).href) {
  const file = process.argv[2];
  if (file === undefined) {
    process.stderr.write(
      'usage: node scripts/process-log/summarize.mts <NITPICKER_PROCESS_LOG file>\n',
    );
    process.exitCode = 2;
  } else {
    process.stdout.write(summaryTable(summarize(readFileSync(file, 'utf8'))));
  }
}
