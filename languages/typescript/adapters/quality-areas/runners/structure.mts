import path from 'node:path';
import { baselinePathsOf } from '../../../../../shared/rules/facts/baseline.mts';
import { isOverLimit } from '../../../../../shared/rules/size/limit-violations.mts';
import { fieldOf, listOf, textOf } from '../../../../../shared/values/readers.mts';
import { readLayout } from '../../../preset/head-policy.mts';
import { typescriptStructureProjectFindings } from '../../../preset/structure/project-findings.mts';
import type { Finding } from '../../static-checks/shared.mts';
import { normalizeStructure } from '../reporting/repository.mts';
import { withFunctionSourceHashes } from '../reporting/source-hashes.mts';
import type { QualityAreaOptions } from '../typed/area-types.mts';
import { perSourceRoot } from '../typed/source-roots.mts';
import { policyExport } from '../typed/tooling.mts';
import { runTypedStructure } from './program/typed-structure.mts';

function unparsedSourceNotes(analysis: unknown, analyzerName: string): Finding[] {
  return listOf(fieldOf(analysis, 'unparsed')).map((entry) => {
    const file = textOf(fieldOf(entry, 'file'));
    return {
      tool: analyzerName,
      rule: 'unparsed-file',
      path: file,
      identity: 'unparsed-file',
      message: `structure could not parse ${file} (${textOf(fieldOf(entry, 'reason'))}), so it measured the other files only.`,
      classification: 'descriptive',
    };
  });
}

export async function runStructure(options: QualityAreaOptions): Promise<Finding[]> {
  const analyzeProductionFiles = await policyExport(
    options,
    'languages/typescript/preset/structure/analyze.mjs',
    'analyzeProductionFiles',
  );
  const typed = await runTypedStructure(options);
  const layout = readLayout();
  const functionFindings = await perSourceRoot(options, layout, (root) => {
    const analysis = analyzeProductionFiles(path.join(options.projectRoot, root), root, {
      layout,
      environment: options.environment,
    });
    return [
      ...normalizeStructure(
        withFunctionSourceHashes(analysis, options.projectRoot, isOverLimit),
        options.analyzerName,
        [root],
      ),
      ...unparsedSourceNotes(analysis, options.analyzerName),
    ];
  });
  return [
    ...functionFindings,
    ...typescriptStructureProjectFindings({ ...options, baselinePaths: baselinePathsOf(options) }),
    ...typed,
  ];
}
