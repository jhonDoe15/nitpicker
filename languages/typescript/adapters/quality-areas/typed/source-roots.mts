import { existingRoots } from '../../../preset/layout.mts';
import type { Finding } from '../../static-checks/shared.mts';
import type { Layout } from '../../typed/head-policy.mts';
import type { QualityAreaOptions } from './area-types.mts';

type AnalyzeRoot = (root: string) => Finding[] | Promise<Finding[]>;

export async function perSourceRoot(
  options: QualityAreaOptions,
  layout: Layout,
  analyze: AnalyzeRoot,
): Promise<Finding[]> {
  const roots = existingRoots(options.projectRoot, layout.sourceRoots);
  const groups = await Promise.all(
    roots.map(async (root) => prefixAggregates(root, roots.length, await analyze(root))),
  );
  return groups.flat();
}

function prefixAggregates(root: string, rootCount: number, findings: Finding[]): Finding[] {
  return rootCount === 1
    ? findings
    : findings.map((finding) =>
        finding.path === '.' ? { ...finding, identity: `${root}|${finding.identity}` } : finding,
      );
}
