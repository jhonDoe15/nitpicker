import type { Finding } from '../../static-checks/shared.mts';
import type { StrykerConfig } from '../../../preset/project-configs/project-config-types.mts';
import { runGit } from '../../../../../core/diff/git/repository/command.mts';
import { diffFromBase } from '../../../../../core/tooling/git/base-diff.mts';
import { globMatcher } from '../../../../../shared/paths/glob.mts';
import { exceptionRoute as routeOf } from '../../../../../shared/exceptions/rule-names.mts';
import { layeredStrykerConfig as untypedLayeredStrykerConfig } from '../../../preset/project-configs/stryker-project-config.mts';
import { readHeadPolicyFile as toolPolicy } from '../../../preset/project-tools/typed/shared-views.mts';
import { layoutTransformFor } from '../../../preset/tool-configs.mts';

type Position = { readonly line?: number; readonly column?: number };

export type MutantLocation = { readonly start?: Position; readonly end?: Position };

export type Mutant = {
  readonly mutatorName: string;
  readonly replacement?: string;
  readonly original?: string | undefined;
  readonly status: string;
  readonly location?: MutantLocation;
  readonly coveredBy?: unknown;
  readonly sourceHash?: string;
  readonly functionName?: string | undefined;
};

export type MutationFile = { readonly mutants?: readonly Mutant[] };

export type MutationReport = { readonly files?: Readonly<Record<string, MutationFile>> };

export type MutationOutcome =
  | { readonly skipped: Finding[]; readonly report?: undefined }
  | {
      readonly report: MutationReport;
      readonly skipped?: undefined;
      readonly notes?: readonly Finding[];
    };

export function gitDiffFromBase(
  baselineRoot: string,
  projectRoot: string,
  args: readonly string[],
): string {
  return diffFromBase({ runGit, baselineRoot, projectRoot, args });
}

export { globMatcher };

export function exceptionRoute(rule: string, path: string): string {
  return String(routeOf({ rule, path, function: undefined, name: undefined, key: undefined }));
}

export function layeredStrykerConfig(
  config: StrykerConfig,
  environment: Readonly<Record<string, string | undefined>>,
): StrykerConfig {
  return untypedLayeredStrykerConfig(config, toolPolicy(environment).tools?.['stryker']);
}

export { layoutTransformFor };
