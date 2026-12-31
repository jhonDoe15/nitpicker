import { createRequire } from 'node:module';
import path from 'node:path';
import { checkoutModulePath } from '../../../../../shared/paths/checkout-module.mts';
import { fieldOf, moduleExporting } from '../../../../../shared/values/readers.mts';
import type { FixContext } from '../typed/project-types.mts';
import type { ToolFinding } from '../typed/reuse-views.mts';

const require = createRequire(import.meta.url);

type StructureFindings = (
  settings: { readonly projectRoot: string; readonly analyzerName: string },
  environment: unknown,
) => readonly ToolFinding[];

export function findingLine({
  location,
}: {
  readonly location?: ToolFinding['location'] | undefined;
}): number {
  return location?.line ?? 1;
}

export function reuseFindingsFor(context: FixContext, rule: string): ToolFinding[] {
  const { structureFindings } = moduleExporting<{ readonly structureFindings: StructureFindings }>(
    require(
      checkoutModulePath(
        path.join(import.meta.dirname, '../../../preset/structure/structure-findings.mjs'),
      ),
    ),
    'structureFindings',
    'The structure findings module does not export structureFindings',
  );
  const environment = fieldOf(context.inputs, 'policyEnvironment') ?? {};
  return structureFindings(
    { projectRoot: context.projectRoot, analyzerName: 'structure' },
    environment,
  ).filter((finding) => finding.rule === rule);
}
