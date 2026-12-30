import type { BesideLint } from '../../eslint/carried/standards/beside-lint.mts';
import type { Finding } from '../../static-checks/shared.mts';

export type QualityAreaOptions = {
  readonly analyzerName: string;
  readonly kind: string;
  readonly projectRoot: string;
  readonly projectPolicyRoot: string;
  readonly policyRoot: string;
  readonly toolRoot: string;
  readonly liveProjectRoot: string;
  readonly runnerProjectRoot?: string;
  readonly snapshot: 'base' | 'head';
  readonly legacyInventory: string;
  readonly crapScoreLimit: number;
  readonly baselineRoot: string | undefined;
  readonly baselineMovesFile: string | undefined;
  readonly mutationScope: readonly string[] | undefined;
  readonly keepCoverageReport?: string | undefined;
  readonly preparedTestResults?: string | undefined;
  readonly preparedBaseTestResults?: string | undefined;
  /** The lint that runs this check beside its own work. */
  readonly beside?: BesideLint | undefined;
  readonly environment: Readonly<Record<string, string | undefined>>;
};

export type AreaReport = {
  readonly findings: readonly Finding[];
  readonly [field: string]: unknown;
};

export type AreaResult = Finding[] | AreaReport;

export type { TextOutput } from '../../../../../core/cli-context.mts';
