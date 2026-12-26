import path from 'node:path';
import { printLine, writeReport } from '../../../../shared/report-output/report-output.mts';
import { analyzeCoupling } from './analyze.mts';
import { cruise } from '../dependency-graph/cruise.mts';
import { existingRoots } from '../layout.mts';
import { readLayout } from '../head-policy.mts';
import { hubLine } from './report-lines/hub-line.mts';

const output = process.stdout;

const layout = readLayout();
const { sourceRoot } = layout;

const projectRoot = path.resolve(import.meta.dirname, '../../../..');
const outputPath = path.join(projectRoot, 'reports/quality/coupling/report.json');
const report = {
  analyzer: 'dependency-cruiser + project coupling metrics',
  policy: 'report-only; no coupling thresholds',
  sourceRoot,
  ...analyzeCoupling(cruise(existingRoots(projectRoot, layout.sourceRoots)), sourceRoot, {
    layout,
  }),
};

await writeReport({
  projectRoot,
  outputPath,
  report,
  output,
  summaryExtras: { stabilityDirectionSignals: report.stabilityDirection.length },
});
printLine(output, '\nHighest-coupled modules (fan-in / fan-out / instability):');
for (const entry of report.hubs) {
  printLine(output, hubLine(entry));
}
