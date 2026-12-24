import {
  analyzersOf,
  type Analyzer,
  type ProfiledAnalyzer,
} from '../../../shared/values/analyzers.mts';
import { listOf } from '../../../shared/values/readers.mts';
import type { Environment } from '../../../shared/processes/environment.mts';
import { callUntyped } from '../../../shared/values/boundaries/untyped-call.mts';
import { applyAnalyzerTimeouts as untypedApplyAnalyzerTimeouts } from '../../../shared/analyzer-timeouts/analyzer-timeouts.mts';
import { typescriptRuntime } from '../../languages/typescript-runtime.mts';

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
  return analyzersOf(
    callUntyped(typescriptRuntime.applyLayout, analyzers, headPolicy, environment),
  );
}

export function applyTestRunner(
  analyzers: readonly Analyzer[],
  headPolicy: object | undefined,
): Analyzer[] {
  return analyzersOf(callUntyped(typescriptRuntime.applyTestRunner, analyzers, headPolicy));
}

export function applyCompilerVersion(
  analyzers: readonly Analyzer[],
  headPolicy: object | undefined,
  environment: Environment,
): Analyzer[] {
  return analyzersOf(
    callUntyped(typescriptRuntime.applyCompilerVersion, analyzers, headPolicy, environment),
  );
}

export function applyCustomRules(
  analyzers: readonly Analyzer[],
  headPolicy: object | undefined,
): Analyzer[] {
  return analyzersOf(callUntyped(typescriptRuntime.applyCustomRules, analyzers, headPolicy));
}

export function applyThresholds(
  analyzers: readonly Analyzer[],
  request: { readonly thresholds: object | undefined; readonly headPolicy: object | undefined },
  environment: Environment,
): Analyzer[] {
  return analyzersOf(
    callUntyped(typescriptRuntime.applyThresholds, analyzers, request, environment),
  );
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
  const result = callUntyped(typescriptRuntime.applyLegacyInventory, analyzers, legacyInventory);
  return listOf(result).filter(isProfiled);
}
