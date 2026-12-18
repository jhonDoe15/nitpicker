import {
  analyzersOf,
  type Analyzer,
  type ProfiledAnalyzer,
} from '../../../shared/values/analyzers.mts';
import type { Environment } from '../../../shared/processes/environment.mts';
import { callUntyped } from '../../../shared/values/boundaries/untyped-call.mts';
import { applyAnalyzerTimeouts as untypedApplyAnalyzerTimeouts } from '../../../shared/analyzer-timeouts/analyzer-timeouts.mts';
import {
  applyLayout as untypedApplyLayout,
  applyLegacyInventory as untypedApplyLegacyInventory,
  applyTestRunner as untypedApplyTestRunner,
  applyThresholds as untypedApplyThresholds,
} from '../../../languages/typescript/preset/diff/configured-analyzers.mts';
import { applyCustomRules as untypedApplyCustomRules } from '../../../languages/typescript/preset/diff/custom-rules.mts';
import { applyCompilerVersion as untypedApplyCompilerVersion } from '../../../languages/typescript/preset/diff/compiler/compiler-version.mts';

export const applyAnalyzerTimeouts: (
  analyzers: readonly ProfiledAnalyzer[],
  timeouts: unknown,
  knownNames: readonly string[],
) => ProfiledAnalyzer[] = untypedApplyAnalyzerTimeouts;

export function applyLayout(
  analyzers: readonly Analyzer[],
  headPolicy: object | undefined,
  environment: Environment,
): Analyzer[] {
  return analyzersOf(callUntyped(untypedApplyLayout, analyzers, headPolicy, environment));
}

export function applyTestRunner(
  analyzers: readonly Analyzer[],
  headPolicy: object | undefined,
): Analyzer[] {
  return analyzersOf(callUntyped(untypedApplyTestRunner, analyzers, headPolicy));
}

export function applyCompilerVersion(
  analyzers: readonly Analyzer[],
  headPolicy: object | undefined,
  environment: Environment,
): Analyzer[] {
  return analyzersOf(callUntyped(untypedApplyCompilerVersion, analyzers, headPolicy, environment));
}

export function applyCustomRules(
  analyzers: readonly Analyzer[],
  headPolicy: object | undefined,
): Analyzer[] {
  return analyzersOf(callUntyped(untypedApplyCustomRules, analyzers, headPolicy));
}

export function applyThresholds(
  analyzers: readonly Analyzer[],
  request: { readonly thresholds: object | undefined; readonly headPolicy: object | undefined },
  environment: Environment,
): Analyzer[] {
  return analyzersOf(callUntyped(untypedApplyThresholds, analyzers, request, environment));
}

function isProfiled(value: unknown): value is ProfiledAnalyzer {
  return (
    typeof value === 'object' && value !== null && 'name' in value && typeof value.name === 'string'
  );
}

export function applyLegacyInventory(
  analyzers: readonly Analyzer[],
  legacyInventory: string | undefined,
): ProfiledAnalyzer[] {
  const result = callUntyped(untypedApplyLegacyInventory, analyzers, legacyInventory);
  return Array.isArray(result) ? result.filter(isProfiled) : [];
}
