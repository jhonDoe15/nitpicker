import path from 'node:path';
import { printLine, writeReport } from '../../../../shared/report-output/report-output.mts';
import { analyzeProductionFiles } from './analyze.mts';
import { readLayout } from './typed/rule-views.mts';
import { rankingLines } from './report-lines/ranking-lines.mts';

const output = process.stdout;

const layout = readLayout();
const { sourceRoot } = layout;

const projectRoot = path.resolve(import.meta.dirname, '../../../..');
const outputPath = path.join(projectRoot, 'reports/quality/structure/report.json');
const report = {
  analyzer: 'TypeScript syntax-tree structural metrics',
  policy: 'report-only; no size, nesting, or parameter thresholds',
  sourceRoot,
  ...analyzeProductionFiles(path.join(projectRoot, sourceRoot), sourceRoot, {
    layout,
    environment: process.env,
  }),
};

await writeReport({ projectRoot, outputPath, report, output });
for (const line of rankingLines(report.rankings)) {
  printLine(output, line);
}
