import { FIXED_SLEEP_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { readFileSync } from 'node:fs';
import { sourceTextReader } from '../function-locator.mts';
import { dropEntityAssociations, dropInheritedVersions } from '../../jpa/jpa-source-filters.mts';
import { ingestSarif, prepareSarif } from '../../../../../shared/ingest/sarif.mts';
import { withWaitAdvice } from '../../../messages/wait-advice.mts';
import { dropSleepsInFakes } from '../../../messages/latency-fakes.mts';
import { withFanOutDetails } from '../../../messages/fan-out/fan-out-details.mts';
import { withLoadEffectSubjects } from '../../../messages/load-effects.mts';
import {
  securitySubject,
  stableName,
  withoutDuplicateSites,
  withSecurityMessages,
} from '../../security/security-advice.mts';
import { withLockEvidence } from '../../../messages/locking/lock-evidence.mts';
import { withProjectTypeMocks } from '../../../messages/mocks/project-mocks.mts';
import { dropNetworkInIntegrationTests } from '../../../messages/isolation/unit-tests.mts';
import { dropRestoredBySuperclass } from '../../../messages/isolation/inherited-restores.mts';
import { withGeneratedMembers } from '../../../messages/generated-members/generated-members.mts';
import { dropComputedReads } from '../../spring/queries/persistent-reads.mts';
import {
  springRoots,
  withSpringTransactionFilters,
} from '../../spring/transactions/transaction-filters.mts';
import { withoutUnconstrainedBodies } from '../../spring/web/request-body-constraints.mts';
import { withoutValidatedBodies } from '../../spring/web/validated-bodies.mts';
import { withCrossedFetches } from '../../jpa/fetches/fetch-filter.mts';
import { withUnindexedForeignKeys } from '../../jpa/foreign-keys/key-filter.mts';
import { withInverseOneToOneAdvice } from '../../jpa/inverse-one-to-one.mts';
import { withoutBackReferences } from '../../jpa/back-references/back-references.mts';
import { withoutMysqlSequenceIds } from '../../jpa/sequence-ids.mts';
import { withoutSpringCoveredReads } from '../../spring/configuration/covered-reads.mts';
import { withoutIdleFileStreams } from './releases/file-streams.mts';
import { withoutIdleSecurity } from '../../security/decisions/security-decisions.mts';
import { withPmdLevels } from './pmd-levels.mts';
import { withGenericPackagesOnce } from './grouped-findings/generic-packages.mts';
import { withRenderedPlaceholders } from '../../../messages/pmd-placeholders/pmd-placeholders.mts';
import { withoutRuntimeCryptoKeys } from './crypto-keys/crypto-key-filter.mts';
import { cutOffSarifReport } from './processing/cut-off-report.mts';
import { pmdProcessingErrors } from './processing/pmd-processing-errors.mts';
import { pmdLogRuleCrashes, pmdLoggedCrashFiles } from './processing/pmd-rule-crashes.mts';
import { pmdLogRulesNotRun } from './processing/load/pmd-rules-not-run.mts';
import { readPmdReport } from './engine/pmd-engine-findings.mts';
import { readSpotbugsReport } from './engine/spotbugs-engine-findings.mts';
import { withoutLineReferences } from '../../../../../shared/ingest/line-references.mts';
import { withSpotbugsSourceContext } from './spotbugs-context.mts';
import { withoutClassesWithoutSource } from './spotbugs-sources.mts';
import { withTracedLogForging } from '../../security/log-forging/log-forging.mts';
import { withInitCyclesGrouped } from './grouped-findings/init-cycles.mts';
import { sourceLocator } from '../../source-locator/source-locator.mts';
import type { JpaFilterOptions, SarifLog, SarifResult } from '../../jpa/jpa-types.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import type { ModuleContext } from '../typed/module-context.mts';
import type { JavaManifest } from '../../../builds/typed/java-manifest.mts';
import {
  fieldOf,
  fieldsOf,
  listOf,
  optionalText,
  parseJson,
  textsOf,
  type Fields,
} from '../../../../../shared/values/readers.mts';

type SarifContext = Pick<ModuleContext, 'projectRoot' | 'reportRoot' | 'roots' | 'sourceRoots'> &
  Partial<Pick<ModuleContext, 'manifest' | 'allSourceRoots' | 'foreignKeys' | 'sequenceIds'>> & {
    readonly spotbugsFilter?: (log: SarifLog) => unknown;
  };
type IdentityKey = (result: SarifResult) => string | undefined;

const PRINTED_PMD_RULES = new Map([['timeout-abandons-async-task', 'timeout-abandons-operation']]);
const ALIAS_RULE = 'ForwardingMethodAlias';
const RENAME_ALIAS_RULE = 'ForwardingMethodAliasRename';
const EMPTY_SARIF: SarifLog = { version: '2.1.0', runs: [] };

function isSarifLog(value: unknown): value is SarifLog {
  return typeof value === 'object' && value !== null;
}

export function readSarifReport(file: string): SarifLog {
  const text = readFileSync(file, 'utf8');
  const log = text.trim() === '' ? EMPTY_SARIF : parsedReport(text);
  return isSarifLog(log) ? log : EMPTY_SARIF;
}

function parsedReport(text: string): unknown {
  try {
    return parseJson(text);
  } catch (error) {
    const repaired = cutOffSarifReport(text);
    if (repaired === undefined) {
      throw error;
    }
    return parseJson(repaired);
  }
}

function withJpaFilters(
  findings: readonly JavaFinding[],
  options: JpaFilterOptions,
  { foreignKeys, sequenceIds }: Pick<SarifContext, 'foreignKeys' | 'sequenceIds'>,
): JavaFinding[] {
  return withoutMysqlSequenceIds(
    withUnindexedForeignKeys(withCrossedFetches(findings, options), {
      ...options,
      checks: foreignKeys,
    }),
    { projectRoot: options.projectRoot, checks: sequenceIds },
  );
}

function printedRule(result: unknown): unknown {
  const printed = PRINTED_PMD_RULES.get(optionalText(fieldOf(result, 'ruleId')) ?? '');
  return printed === undefined ? result : { ...fieldsOf(result), ruleId: printed };
}

function withPrintedRules(report: Fields): Fields {
  return {
    ...report,
    runs: listOf(report['runs']).map((run) => ({
      ...fieldsOf(run),
      results: listOf(fieldOf(run, 'results')).map(printedRule),
    })),
  };
}

function preparedReport(
  log: SarifLog,
  { roots, sourceRoots, projectRoot }: SarifContext,
  identityKey: IdentityKey,
): SarifLog {
  const locate = sourceLocator(projectRoot, sourceRoots);
  return prepareSarif(log, { roots, sourceRoots, projectRoot, locate, identityKey });
}

function withOneAliasRule(log: Fields): Fields {
  return {
    ...log,
    runs: listOf(log['runs']).map((run) => ({
      ...fieldsOf(run),
      results: listOf(fieldOf(run, 'results')).map((result) =>
        fieldOf(result, 'ruleId') === RENAME_ALIAS_RULE
          ? { ...fieldsOf(result), ruleId: ALIAS_RULE }
          : result,
      ),
    })),
  };
}

function pmdFindings(raw: SarifLog, context: SarifContext): JavaFinding[] {
  const { projectRoot } = context;
  const sourceText = sourceTextReader(projectRoot);
  const current = withoutIdleFileStreams(raw, context.manifest?.['compiler']);
  const prepared = preparedReport(current, context, (result) => {
    const text = optionalText(fieldOf(result.message, 'text'));
    return text === undefined ? undefined : withoutLineReferences(text);
  });
  const pmd = withOneAliasRule(
    withLockEvidence(
      withPrintedRules(
        withLoadEffectSubjects(withGenericPackagesOnce(withPmdLevels(prepared), sourceText), {
          projectRoot,
        }),
      ),
      { projectRoot },
    ),
  );
  const constrained = withoutUnconstrainedBodies(
    withoutRuntimeCryptoKeys(
      withRenderedPlaceholders(ingestSarif(pmd, { tool: 'pmd' }).findings, {
        sourceText,
      }),
      { sourceText },
    ),
    { projectRoot, roots: springRoots(context), readText: sourceText },
  );
  return withoutSpringCoveredReads(constrained);
}

function withProjectFilters(findings: JavaFinding[], context: SarifContext): JavaFinding[] {
  const { projectRoot, allSourceRoots = [], manifest = {} } = context;
  const mainRoots = [...allSourceRoots, ...(manifest.kotlinSourceRoots ?? [])];
  const testRoots = [
    ...(manifest.testSourceRoots ?? []),
    ...(manifest.kotlinTestSourceRoots ?? []),
  ];
  const sources = { projectRoot, sourceRoots: allSourceRoots };
  const spring = { projectRoot, roots: springRoots(context) };
  const steps: readonly ((current: JavaFinding[]) => JavaFinding[])[] = [
    (current) => withSpringTransactionFilters(current, context),
    (current) => dropComputedReads(current, spring),
    (current) => withoutValidatedBodies(current, spring),
    (current) => withGeneratedMembers(current, { projectRoot }),
    (current) => withJpaFilters(current, sources, context),
    (current) => dropInheritedVersions(current, sources),
    (current) => withInverseOneToOneAdvice(current, { projectRoot }),
    (current) => withoutBackReferences(current, sources),
    (current) => withProjectTypeMocks(current, { projectRoot, mainRoots }),
    (current) => dropNetworkInIntegrationTests(current, { projectRoot, testRoots }),
    (current) =>
      dropRestoredBySuperclass(current, { projectRoot, roots: [...testRoots, ...mainRoots] }),
    (current) => dropSleepsInFakes(current, { rule: FIXED_SLEEP_RULE, projectRoot, mainRoots }),
    (current) => withWaitAdvice(current, { manifest, projectRoot }),
    (current) => withFanOutDetails(current, { projectRoot }),
  ];
  return steps.reduce((current, step) => step(current), findings);
}

export function sarifFindings(context: SarifContext): JavaFinding[] {
  const { projectRoot } = context;
  const pmd = readPmdReport(context.reportRoot, readSarifReport);
  const spotbugs = preparedReport(
    readSpotbugsReport(context.reportRoot, readSarifReport),
    context,
    (result) => securitySubject(result, spotbugsSubject(result)),
  );
  const sourced = withoutClassesWithoutSource(
    dropEntityAssociations(spotbugs, projectRoot),
    projectRoot,
  );
  const withSources = withInitCyclesGrouped(withSpotbugsSourceContext(sourced.log, projectRoot));
  const filtered = context.spotbugsFilter?.(withSources) ?? withSources;
  const secured = withTracedLogForging(
    withSecurityMessages(withoutDuplicateSites(isSarifLog(filtered) ? filtered : EMPTY_SARIF, pmd)),
    {
      projectRoot,
      resourceRoots: logResourceRoots(context.manifest),
      sourceRoots: textsOf(context.allSourceRoots),
    },
  );
  const decided = withoutIdleSecurity(secured, {
    projectRoot,
    sourceRoots: textsOf(context.allSourceRoots),
    compiler: context.manifest?.['compiler'],
  });
  return [
    ...withProjectFilters(pmdFindings(pmd, context), context),
    ...pmdProcessingErrors(pmd, {
      ...context,
      loggedCrashFiles: pmdLoggedCrashFiles(context.reportRoot, projectRoot),
    }),
    ...pmdLogRuleCrashes(context.reportRoot, projectRoot),
    ...pmdLogRulesNotRun(context.reportRoot),
    ...ingestSarif(fieldsOf(decided), { tool: 'spotbugs' }).findings,
    ...sourced.unplaced,
  ];
}

function logResourceRoots(manifest: JavaManifest = {}): string[] {
  const declared = manifest.resourceRoots ?? [];
  const beside = (manifest.sourceRoots ?? []).map((root) =>
    root.replace(/[\\/](?:java|kotlin)[\\/]?$/u, '/resources'),
  );
  return [...new Set([...declared, ...beside, 'src/main/resources'])];
}

function spotbugsSubject(result: SarifResult): string | undefined {
  const args = result.message?.arguments;
  const subject =
    Array.isArray(args) && args.length > 0
      ? args.join(' ')
      : optionalText(fieldOf(result.message, 'text'));
  return typeof subject === 'string' ? stableName(subject) : subject;
}
