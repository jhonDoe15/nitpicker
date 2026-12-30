import path from 'node:path';
import type { Trace } from '../../../../../shared/engine/engine-rows.mts';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import type { BesideLint } from '../../../adapters/eslint/carried/standards/beside-lint.mts';
import { standardsPlan } from '../../../adapters/oxlint/plan/engine-plan.mts';
import type {
  LintMessage,
  LintResult,
  PlanGroup,
} from '../../../adapters/oxlint/plan/oxlint-shapes.mts';
import { standardsRequest } from '../../eslint-config/shipped/policy-request.mts';
import { type EngineLinted, lintWithEngine } from './engine-lint.mts';

export type { LintMessage, LintResult };

type PolicyLint = {
  readonly root: string;
  readonly files: readonly string[];
  readonly environment: Environment;
  readonly trace?: Trace | undefined;
  readonly engine?: typeof lintWithEngine;
  readonly beside?: BesideLint | undefined;
};

async function rulesByAbsolutePath({
  root,
  files,
  environment,
}: PolicyLint): Promise<ReadonlyMap<string, PlanGroup['rules']>> {
  const relative = files.map((file) => path.relative(root, path.resolve(root, file)));
  const asked = standardsRequest(environment);
  const { groups } = await standardsPlan({ root, environment }, relative, asked);
  return new Map(
    groups.flatMap((group) =>
      group.files.map((file) => [path.join(root, file), group.rules] as const),
    ),
  );
}

function byFile(left: LintResult, right: LintResult): number {
  return left.filePath.localeCompare(right.filePath);
}

async function unreadResults(
  root: string,
  unparsed: EngineLinted['unparsed'],
): Promise<LintResult[]> {
  if (unparsed.length === 0) {
    return [];
  }
  const { parserFor } = await import('./parse-failures.mts');
  const parse = parserFor(root);
  return Promise.all(
    unparsed.map(async ({ file, reason }) => {
      const outcome = await parse(file);
      return outcome.parsed ? refusedByEngine(file, reason) : outcome.result;
    }),
  );
}

function refusedByEngine(file: string, reason: string): LintResult {
  const message = `nitpicker's engine cannot read this file: ${reason}`;
  return {
    filePath: file,
    messages: [{ ruleId: undefined, fatal: true, severity: 2, message, line: 0, column: 0 }],
  };
}

export async function lintPolicy(request: PolicyLint): Promise<LintResult[]> {
  const { root, files, environment, trace, beside, engine = lintWithEngine } = request;
  if (files.length === 0) {
    return [];
  }
  const linted = await engine({
    rulesByFile: () => rulesByAbsolutePath(request),
    root,
    environment,
    trace,
    beside,
  });
  return [...linted.results, ...(await unreadResults(root, linted.unparsed))].sort(byFile);
}
