import { createRequire } from 'node:module';
import path from 'node:path';
import { checkoutModulePath as untypedCheckoutModulePath } from '../../../../../shared/paths/checkout-module.mts';
import { fieldOf, moduleExporting } from '../../../../../shared/values/readers.mts';
import type { FixContext } from '../typed/project-types.mts';
import type { ToolFinding } from '../typed/reuse-views.mts';

const require = createRequire(import.meta.url);
const checkoutModulePath: (file: string) => string = untypedCheckoutModulePath;

type ReuseFindings = (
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
  const { reuseFindings } = moduleExporting<{ readonly reuseFindings: ReuseFindings }>(
    require(
      checkoutModulePath(
        path.join(import.meta.dirname, '../../../preset/structure/reuse/reuse-findings.mjs'),
      ),
    ),
    'reuseFindings',
    'The reuse findings module does not export reuseFindings',
  );
  const environment = fieldOf(context.inputs, 'policyEnvironment') ?? {};
  return reuseFindings(
    { projectRoot: context.projectRoot, analyzerName: 'structure' },
    environment,
  ).filter((finding) => finding.rule === rule);
}
