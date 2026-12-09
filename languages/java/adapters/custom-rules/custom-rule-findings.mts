import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { customFindings, type Finding } from '../../../../shared/custom-rules/findings.mts';
import { javaReportRows } from '../../../../shared/custom-rules/java-rows.mts';
import { ruleHeaderOf } from '../../../../shared/custom-rules/rule-headers.mts';
import { CUSTOM_RULES_ANALYZER } from '../../../../shared/custom-rules/settings.mts';
import type { EngineFinding } from '../../../../shared/engine/engine-rows.mts';
import {
  fieldOf,
  listOf,
  optionalText,
  parseJson,
} from '../../../../shared/values/readers.mts';
import {
  CUSTOM_RULES_REPORT,
  CUSTOM_RULES_RUN,
} from '../../builds/custom-rules/custom-rules-engine.mts';

export const CUSTOM_RULES_FAILED_RULE = 'custom-rules/engine-failed';

type ModuleReport = {
  readonly reportRoot: string;
  readonly projectRoot: string;
  /** The project root as given, resolved, and with its links resolved: the engine names files under one of them. */
  readonly roots: readonly string[];
};

function withProjectPath(row: EngineFinding, roots: readonly string[]): EngineFinding[] {
  const root = roots.find((candidate) => row.file.startsWith(`${candidate}${path.sep}`));
  return root === undefined
    ? []
    : [{ ...row, file: path.relative(root, row.file).replaceAll(path.sep, '/') }];
}

function failed(reason: string): Finding {
  return {
    tool: CUSTOM_RULES_ANALYZER,
    rule: CUSTOM_RULES_FAILED_RULE,
    path: '.',
    identity: CUSTOM_RULES_FAILED_RULE,
    message: `nitpicker-engine failed on the custom rules, so they did not run: ${reason}`,
    classification: 'tool-error',
  };
}

/** The findings of the project's `java` custom rules that the module's lint step ran, if it ran any. */
export function readCustomRuleFindings({ reportRoot, projectRoot, roots }: ModuleReport): Finding[] {
  const ran = path.join(reportRoot, CUSTOM_RULES_RUN);
  if (!existsSync(ran)) {
    return [];
  }
  const run = parseJson(readFileSync(ran, 'utf8'));
  const failure = optionalText(fieldOf(run, 'failure'));
  if (failure !== undefined) {
    return [failed(failure)];
  }
  let reported: EngineFinding[];
  try {
    reported = javaReportRows(path.join(reportRoot, CUSTOM_RULES_REPORT));
  } catch (error) {
    return [failed(error instanceof Error ? error.message : String(error))];
  }
  const rows = reported.flatMap((row) => withProjectPath(row, roots));
  const rules = listOf(fieldOf(run, 'rules')).map(ruleHeaderOf);
  return customFindings(CUSTOM_RULES_ANALYZER, { root: projectRoot, rows, rules });
}
