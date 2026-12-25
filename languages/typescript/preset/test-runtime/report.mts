import path from 'node:path';
import { printLine, writeReport } from '../../../../shared/report-output/report-output.mts';
import { cruise } from '../dependency-graph/cruise.mts';
import { analyzeTestRuntime, loadModuleSources } from './analyze.mts';
import { workspaceSourceIn } from './workspace-sources/workspace-sources.mts';
import { readLayout } from '../head-policy.mts';
import { existingRoots } from '../layout.mts';

const output = process.stdout;

const layout = readLayout();

const projectRoot = path.resolve(import.meta.dirname, '../../../..');
const outputPath = path.join(projectRoot, 'reports/quality/test-runtime/report.json');
const graph = cruise(existingRoots(projectRoot, layout.graphRoots));
const report = {
  analyzer: 'dependency-cruiser resolved runtime graph',
  policy: 'report-only; tests without a verified production runtime are findings',
  ...(await (async () =>
    analyzeTestRuntime(graph, {
      layout,
      productionRoots: layout.sourceRoots,
      isWorkspaceSource: workspaceSourceIn(projectRoot),
      sourceTexts: await loadModuleSources(graph, projectRoot, layout),
    }))()),
};

await writeReport({ projectRoot, outputPath, report, output });
if (report.findings.length > 0) {
  printLine(output, '\nTests without a verified production runtime:');
  for (const finding of report.findings) {
    printLine(output, `${finding.category}\t${finding.test}`);
  }
  process.exitCode = 1;
}
