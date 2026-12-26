import type { ModuleLimits } from '../../../reporting/typed/module-context.mts';
import { REVIEW_TOOL, SOURCE_TOOL } from '../../../../catalog/kotlin/rules/review-rule-names.mts';
import { exceptionRoute } from '../../../../../../shared/exceptions/rule-names.mts';
import { exceptionMatcher } from '../../../../../../shared/rules/exceptions.mts';
import { inModule } from '../../../../builds/paths/module-path.mts';
import { definedField } from '../../../../../../shared/messages/messages.mts';
import { createIdentityCounter } from '../../../../../../shared/ingest/report-records.mts';
import {
  appendSentence,
  hasExceptionRoute,
} from '../../../../../../shared/messages/exception-sentence.mts';

import type { FindingFactory, ReviewFinding } from '../typed/review-finding-types.mts';

const PRINTED_TOOLS = new Set([REVIEW_TOOL, SOURCE_TOOL]);

type RouteTarget = { tool: string; rule: string; file: string; message: string };

function withRoute(input: RouteTarget): string {
  const { tool, rule, file, message } = input;
  if (hasExceptionRoute(message)) {
    return message;
  }
  const exceptionRule = PRINTED_TOOLS.has(tool) ? `${tool}/${rule}` : rule;
  return appendSentence(
    message,
    exceptionRoute({
      rule: exceptionRule,
      path: file,
      function: undefined,
      key: undefined,
      name: undefined,
    }),
  );
}

export function findingFactory(): FindingFactory {
  const next = createIdentityCounter();
  return ({ tool = REVIEW_TOOL, rule, file, line, symbol, key, message, allowedForm }) => ({
    tool,
    rule,
    path: file,
    identity: next(`${rule}:${key ?? symbol}`),
    symbol,
    location: { line },
    message: withRoute({ tool, rule, file, message: message ?? '' }),
    ...definedField('allowedForm', allowedForm),
    classification: 'enforceable',
  });
}

const COVERED_FINDINGS: Record<string, string[]> = {
  'kotlin-source/HttpWithoutTimeout': [
    'pmd/SpringHttpClientTimeouts',
    'pmd/SpringHttpClientPerCall',
  ],
  'kotlin-source/ReactorBlockWithoutTimeout': ['kotlin-source/BlockingCallInCoroutine'],
  'kotlin-source/UnboundedWait': ['kotlin-source/BlockingCallInCoroutine'],
  'kotlin-source/CatchOnlyLogsOrReturnsDefault': [
    'pmd/SwallowedInterrupt',
    'pmd/SwallowedCancellation',
  ],
  'detekt.coroutines.SleepInsteadOfDelay': ['pmd/FixedSleepInTest'],
};

function printedRule({ tool, rule }: { tool: string; rule: string }): string {
  return tool === 'detekt' ? rule : `${tool}/${rule}`;
}

function lineKey(
  rule: string,
  { path, location }: { path: string; location?: { line?: number | undefined } | undefined },
): string {
  return `${rule}\0${path}\0${String(location?.line)}`;
}

export function withoutCoveredFindings<
  Found extends Pick<ReviewFinding, 'tool' | 'rule' | 'path'> & {
    location?: { line?: number | undefined } | undefined;
  },
>(
  findings: Found[],
  { exceptions = [], modulePath }: Pick<ModuleLimits, 'exceptions' | 'modulePath'> = {},
): Found[] {
  const lifted = exceptionMatcher(exceptions);
  const reported = new Set(
    findings
      .filter(
        (finding) =>
          PRINTED_TOOLS.has(finding.tool) &&
          !lifted(printedRule(finding), inModule(modulePath, finding.path)),
      )
      .map((finding) => lineKey(printedRule(finding), finding)),
  );
  return findings.filter(
    (finding) =>
      !(COVERED_FINDINGS[printedRule(finding)] ?? []).some((covering) =>
        reported.has(lineKey(covering, finding)),
      ),
  );
}
