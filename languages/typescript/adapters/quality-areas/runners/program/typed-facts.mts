import path from 'node:path';
import type { QualityAreaOptions } from '../../typed/area-types.mts';
import { layoutTransformFor } from '../../../typed/head-policy.mts';
import { typedCompiler } from '../../../typed-engine/typed-compiler.mts';
import { linkPolicyFile } from '../../../../../../core/tooling/policy-links.mts';
import { IMPORT_SCANS_VARIABLE } from '../../../../../../shared/engine/import-scans/import-scans-folder.mts';
import {
  TROUBLESHOOTING_ANCHORS,
  troubleshootingUrl,
} from '../../../../../../shared/messages/troubleshooting.mts';
import { repositoryListing } from '../../../../../../shared/project-files/project-files.mts';
import { readLayout } from '../../../../preset/head-policy.mts';
import { generatedConfigAdvice } from '../../../hints/tool-failure-hint.mts';
import { missingBaseOf } from '../../../oxlint/run/missing-base/missing-base.mts';
import { policyFile } from '../../typed/tooling.mts';

const TYPESCRIPT_CONFIG = 'languages/typescript/preset/defaults/tsconfig.quality.json';
const LINK_NAME = '.nitpicker-diff-typed-structure-tsconfig.json';

type Options = Pick<QualityAreaOptions, 'projectRoot' | 'policyRoot' | 'environment'>;

/** What the engine's typed checks need to know, or undefined when they are off. */
export type TypedFacts = Readonly<Record<string, unknown>> | undefined;

function repositoryAround(projectRoot: string): unknown {
  const repository = repositoryListing(projectRoot);
  if (repository === undefined) {
    return {};
  }
  const { root, files, submodules } = repository;
  return root === path.resolve(projectRoot) ? { submodules } : { root, files, submodules };
}

function configHelp(projectRoot: string, url: string | undefined): string | undefined {
  const missing = missingBaseOf(path.join(projectRoot, 'tsconfig.json'));
  const advice =
    missing === undefined ? undefined : generatedConfigAdvice(`Cannot read file '${missing}'`);
  const help = [advice, url === undefined ? undefined : `See ${url}`].filter(Boolean).join(' ');
  return help === '' ? undefined : help;
}

/** Runs `check` with the project's strict config beside its own, since `extends` and globs start from there. */
export function withTypedFacts<T>(options: Options, check: (typed: TypedFacts) => T): T {
  const { projectRoot, policyRoot, environment } = options;
  const compiler = typedCompiler(environment);
  if (compiler === undefined) {
    return check(undefined);
  }
  const url = troubleshootingUrl(TROUBLESHOOTING_ANCHORS.typescriptConfigUnreadable);
  const installed = linkPolicyFile(
    policyFile(policyRoot, TYPESCRIPT_CONFIG),
    path.join(projectRoot, LINK_NAME),
    layoutTransformFor(TYPESCRIPT_CONFIG, readLayout(environment)),
  );
  try {
    return check({
      ...compiler,
      config: installed.targetPath,
      configHelp: configHelp(projectRoot, url),
      scans: environment[IMPORT_SCANS_VARIABLE],
      repository: repositoryAround(projectRoot),
    });
  } finally {
    installed.remove();
  }
}
