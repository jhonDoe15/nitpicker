import path from 'node:path';
import { linkPolicyFile } from '../../../../core/tooling/policy-links.mts';
import { PACKAGE_ROOT } from '../../../../core/tooling/tool-resolution.mts';
import { RUN_FILE_PREFIX } from '../../../../shared/project-files/folders/entry-digests.mts';
import { forOlderCompilers } from '../../adapters/typecheck/removed-options/inherited-config.mts';
import type { LinkedPolicyFile } from '../../adapters/typed/tooling.mts';
import { tsconfigTransformFor } from '../../preset/tool-configs.mts';
import type { Layout } from '../typed/fix-views.mts';
import { eslintPolicy } from './eslint-run.mts';

/** Writes the tsconfig that a fix run lints with into the project, until `remove` is called. */
export function linkFixTsconfig(projectRoot: string, layout: Layout): LinkedPolicyFile {
  const policyFile = String(eslintPolicy.policyFiles[0]);
  return linkPolicyFile(
    path.join(PACKAGE_ROOT, policyFile),
    path.join(projectRoot, `${RUN_FILE_PREFIX}fix-tsconfig.json`),
    forOlderCompilers(tsconfigTransformFor(policyFile, layout)),
  );
}
