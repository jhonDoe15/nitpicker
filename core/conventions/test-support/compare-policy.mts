import path from 'node:path';
import { comparisonPolicy, snapshotPolicy } from '../resolve.mts';
import type { ComparisonRun } from '../typed/convention-types.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';

type ComparedRequest = {
  readonly root: string;
  readonly config: NitpickerConfig;
  readonly directory?: string | undefined;
  readonly resolvers: {
    readonly resolveHeadPolicy: (config: NitpickerConfig, projectRoot: string) => unknown;
    readonly resolveComparison: (
      repositoryRoot: string,
      baseRef: string,
    ) => { readonly mergeBaseSha: string };
  };
};

export type ComparedResult = { readonly conventions: unknown; readonly printed: string };

export function comparedConventions({
  root,
  config,
  directory = '',
  resolvers,
}: ComparedRequest): ComparedResult {
  const chunks: string[] = [];
  const projectRoot = path.join(root, directory);
  const policy = comparisonPolicy(
    {
      config,
      currentProjectRoot: projectRoot,
      headPolicy: resolvers.resolveHeadPolicy(config, projectRoot),
      stdout: { write: (chunk) => chunks.push(chunk) },
      repositoryRoot: root,
      base: { baseRef: 'main' },
    },
    resolvers.resolveComparison,
  );
  return { conventions: policy['conventions'], printed: chunks.join('') };
}

export function followedConventions(
  request: Omit<ComparisonRun, 'repositoryRoot' | 'base' | 'stdout'>,
): ComparedResult {
  const chunks: string[] = [];
  const policy = snapshotPolicy({ ...request, stdout: { write: (chunk) => chunks.push(chunk) } });
  return { conventions: policy['conventions'], printed: chunks.join('') };
}
