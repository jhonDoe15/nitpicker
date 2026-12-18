import path from 'node:path';
import { readSpringConfigFindings } from '../../spring/java-spring.mts';
import { type Findings, findingsFrom } from '../test-coverage/coverage-findings.mts';
import { fieldOf, fieldsOf, textOf, textsOf } from '../../../../../shared/values/readers.mts';

type Options = Readonly<Record<string, unknown>>;

export const SOURCE_ROOTS = 'sourceRoots';

export function listsOf(manifest: unknown, ...lists: readonly string[]): string[] {
  return lists.flatMap((list) => textsOf(fieldOf(manifest, list)));
}

function baselineRootOf(options: Options): string | undefined {
  const baseline = options['baseline'];
  const root = fieldOf(baseline, 'baselineRoot');
  return fieldOf(baseline, 'snapshot') === 'head' && root !== undefined
    ? path.join(textOf(root), textOf(options['modulePath'] ?? ''))
    : undefined;
}

export function springFindings(projectRoot: string, manifest: unknown, options: Options): Findings {
  return fieldOf(manifest, 'spring') === true
    ? findingsFrom(readSpringConfigFindings, projectRoot, {
        ...fieldsOf(manifest),
        sourceRoots: [...new Set(listsOf(manifest, SOURCE_ROOTS, 'kotlinSourceRoots'))],
        baselineRoot: baselineRootOf(options),
      })
    : [];
}
