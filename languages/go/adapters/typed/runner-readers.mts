import { applyFindingPolicy as untypedApplyPolicy } from '../../../../shared/findings/finding-policy.mts';
import { readHeadPolicyFile as untypedHeadPolicy } from '../../../../shared/head-policy.mts';
import { parseRunnerArguments as untypedParse } from '../../../../core/tooling/runner-arguments.mts';
import { precedenceToolNames as untypedPrecedence } from '../../../../core/tooling/runner-language/precedence-tools.mts';
import { describeError as untypedDescribeError } from '../../../../shared/messages/error-chain.mts';
import { sharedRouteRule as untypedSharedRouteRule } from '../../../../shared/exceptions/routes.mts';
import { fieldOf, fieldsOf, listOf, textOf } from '../../../../shared/values/readers.mts';
import { callUntyped as call } from '../../../../shared/values/boundaries/untyped-call.mts';
import { isRow } from './row-readers.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import type { FindingRow, GoPolicy } from '../go-types.mts';

function rowsOf(value: unknown): FindingRow[] {
  return listOf(value).filter(isRow);
}

export function sharedRouteRule(finding: FindingRow): string | undefined {
  const rule: unknown = call(untypedSharedRouteRule, finding);
  return typeof rule === 'string' ? rule : undefined;
}

export function applyFindingPolicy(
  findings: readonly FindingRow[],
  options: Readonly<Record<string, unknown>>,
): FindingRow[] {
  return rowsOf(call(untypedApplyPolicy, findings, options));
}

export function readHeadPolicyFile(
  environment: Environment | undefined,
): Readonly<Record<string, unknown>> {
  return fieldsOf(call(untypedHeadPolicy, environment));
}

export function parseSharedArguments(
  shared: readonly string[],
  runner: string,
): { projectRoot: string; policy: GoPolicy } {
  const parsed = call(untypedParse, shared, { runner, precedenceTools: call(untypedPrecedence) });
  return {
    projectRoot: textOf(fieldOf(parsed, 'projectRoot')),
    policy: fieldsOf(fieldOf(parsed, 'policy')),
  };
}

export function describeError(error: unknown): string {
  return textOf(call(untypedDescribeError, error));
}
