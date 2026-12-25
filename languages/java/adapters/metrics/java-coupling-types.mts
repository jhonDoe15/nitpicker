import type { CycleFeatures } from '../../guards/typed/cycle-types.mts';
import type {
  FeatureRole as SharedFeatureRole,
  PublicFeatureRole,
} from '../../../../shared/rules/features/typed/role-types.mts';
import type { CouplingReport } from '../../../../shared/rules/typed/coupling-report-types.mts';

export type CouplingEdge = { readonly source: string; readonly target: string };

export type FeatureRole = SharedFeatureRole | PublicFeatureRole;

type CouplingFeatures = {
  readonly classFiles?: ReadonlyMap<string, string> | undefined;
  readonly generatedFiles: ReadonlySet<string>;
};

type KotlinModules = {
  readonly fileOf: ReadonlyMap<string, string>;
  readonly moduleOf: ReadonlyMap<string, string>;
};

export type CouplingOptions = {
  readonly classes: readonly string[];
  readonly edges: readonly CouplingEdge[];
  readonly fileOf: (className: string) => string;
  readonly moduleOf?: (className: string) => string;
  readonly layout?: unknown;
};

export type CouplingProject = {
  readonly projectRoot: string;
  readonly sourceRoots: readonly string[];
  readonly kotlin?: KotlinModules | undefined;
  readonly files?: ReadonlyMap<string, string | undefined> | undefined;
  readonly otherLanguages?: ReadonlyMap<string, string | undefined> | undefined;
  readonly layout?: unknown;
  readonly features?: (CouplingFeatures & CycleFeatures) | undefined;
};

export type { CouplingReport };
