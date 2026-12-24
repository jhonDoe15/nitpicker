import path from 'node:path';
import { readSpringConfigFindings } from '../../spring/java-spring.mts';
import { runsJpa } from '../../spring/spring-config-files.mts';
import type { JpaRoots } from '../../spring/typed/spring-types.mts';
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

export function jpaModules(modules: readonly unknown[]): JpaRoots | undefined {
  const manifests = modules.map((module) => fieldOf(module, 'manifest'));
  const able = manifests.filter((manifest) => runsJpa(listsOf(manifest, 'springClasspath')));
  return able.length === manifests.length
    ? undefined
    : {
        sourceRoots: able.flatMap((manifest) =>
          listsOf(manifest, SOURCE_ROOTS, 'kotlinSourceRoots'),
        ),
        resourceRoots: able.flatMap((manifest) => listsOf(manifest, 'resourceRoots')),
      };
}

export function springFindings(
  projectRoot: string,
  {
    manifest,
    options,
    modules = [],
  }: {
    readonly manifest: unknown;
    readonly options: Options;
    readonly modules?: readonly unknown[];
  },
): Findings {
  return fieldOf(manifest, 'spring') === true
    ? findingsFrom(readSpringConfigFindings, projectRoot, {
        ...fieldsOf(manifest),
        sourceRoots: [...new Set(listsOf(manifest, SOURCE_ROOTS, 'kotlinSourceRoots'))],
        baselineRoot: baselineRootOf(options),
        jpaModules: jpaModules(modules),
      })
    : [];
}
