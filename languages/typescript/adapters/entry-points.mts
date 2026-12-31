import path from 'node:path';
import { checkoutModulePath } from '../../../shared/paths/checkout-module.mts';
import { sourceRoots as defaultSourceRoots } from '../preset/layout.mts';

type EntryPointSettings = {
  readonly version?: string | undefined;
  readonly configurationHash?: string | undefined;
  readonly exclusions?: readonly string[] | undefined;
  readonly sourceRoots?: readonly string[] | undefined;
  readonly shardWeight?: number | undefined;
};

type EntryPointRoots = {
  readonly projectRoot: string;
  readonly policyRoot: string;
  readonly toolRoot: string;
};

export const ANALYZER_NAME = 'entry-points';
const runnerPath = checkoutModulePath(path.join(import.meta.dirname, 'entry-points-runner.mjs'));

export function createEntryPointAnalyzer({
  version,
  configurationHash,
  exclusions,
  sourceRoots = defaultSourceRoots,
  shardWeight = 1,
}: EntryPointSettings): {
  readonly name: string;
  readonly createInvocation: (roots: EntryPointRoots) => {
    command: string;
    args: string[];
    cwd: string;
    launch: 'hosted';
  };
  readonly [field: string]: unknown;
} {
  return {
    name: ANALYZER_NAME,
    version,
    configurationHash,
    exclusions,
    shardWeight,
    createInvocation({ projectRoot, policyRoot, toolRoot }) {
      return {
        command: process.execPath,
        args: [
          runnerPath,
          '--project-root',
          projectRoot,
          '--policy-root',
          policyRoot,
          '--tool-root',
          toolRoot,
          ...sourceRoots.flatMap((sourceRoot) => ['--source-root', sourceRoot]),
        ],
        cwd: toolRoot,
        launch: 'hosted',
      };
    },
  };
}
