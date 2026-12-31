import type { PresetId } from '../languages/presets.mts';
import { DEAD_CODE_RULES, FUNCTION_STRUCTURE_LIMITS, RULE_IDS } from '../policy.mts';
import {
  CHANGE_HISTORY_TOOL,
  HISTORY_RULE_IDS,
  HYGIENE_RULE_IDS,
  PACKAGE_RULE_IDS,
} from '../project-rules/hygiene-rules.mts';
import { SIZE_RULE_IDS } from '../project-rules/size-rules.mts';
import { DESIGN_RULE_IDS } from '../project-rules/design/design-rules.mts';
import { DOMAIN_RULE_IDS } from '../project-rules/domain/domain-rules.mts';

const STRUCTURE_TOOL = 'structure';
const MUTATION_TOOL = 'mutation';
const MUTMUT_TOOL = 'mutmut';
const DUPLICATES_TOOL = 'duplicates';
const DEAD_CODE_TOOL = 'dead-code';
const FACTS_TOOL = 'facts';
const CODING_STANDARDS_TOOL = 'coding-standards';
const COUPLING_TOOL = 'coupling';
const TEST_RUNTIME_TOOL = 'test-runtime';
const REPOSITORY_HYGIENE_TOOL = 'repository-hygiene';

const STRUCTURE_RULES = [
  ...Object.values(FUNCTION_STRUCTURE_LIMITS).map(({ ruleId }) => ruleId),
  ...Object.values(SIZE_RULE_IDS),
  RULE_IDS.fileLines,
  RULE_IDS.lineLength,
  RULE_IDS.folderFiles,
];

export const CODING_STANDARDS_RULES: readonly string[] = ['public-contract-production-use'];
export const CODING_STANDARDS_RULE_PREFIXES: readonly string[] = [
  'runtime-boundary/',
  'callback-protocol/',
];

export const DEPENDENCY_RULES: readonly string[] = [
  'no-production-to-test',
  'no-production-cycles',
  'feature-internals-only-through-index',
  'features-do-not-import-other-feature-internals',
  'shared-does-not-import-features',
  'features-do-not-import-composition-root',
  'domain-does-not-import-adapters',
  'domain-does-not-import-node-io',
  'domain-does-not-import-network-or-database-clients',
  'domain-does-not-import-the-logger',
  'domain-does-not-import-module-state',
  'domain-does-not-import-id-libraries',
  'domain-does-not-reach-io-through-shared',
];

const RULE_TOOLS = new Map<string, string[]>([
  ...STRUCTURE_RULES.map((rule): [string, string[]] => [rule, [STRUCTURE_TOOL]]),
  [RULE_IDS.crapScoreLimit, ['crap']],
  [RULE_IDS.crapCoverageUnknown, ['crap']],
  [RULE_IDS.changedBranchCoverage, ['coverage', 'jacoco', 'coverage-py']],
  [RULE_IDS.mutantSurvived, [MUTATION_TOOL, 'pit', MUTMUT_TOOL]],
  [RULE_IDS.mutantNoCoverage, [MUTATION_TOOL, 'pit', MUTMUT_TOOL]],
  [RULE_IDS.duplicateClone, [DUPLICATES_TOOL]],
  [RULE_IDS.stabilityDirection, [COUPLING_TOOL]],
  ...DEAD_CODE_RULES.map((rule): [string, string[]] => [rule, [DEAD_CODE_TOOL]]),
  ...Object.values(HYGIENE_RULE_IDS).map((rule): [string, string[]] => [
    rule,
    [REPOSITORY_HYGIENE_TOOL],
  ]),
  ...Object.values(HISTORY_RULE_IDS).map((rule): [string, string[]] => [
    rule,
    [CHANGE_HISTORY_TOOL],
  ]),
  ...Object.values(PACKAGE_RULE_IDS).map((rule): [string, string[]] => [rule, [DEAD_CODE_TOOL]]),
  [RULE_IDS.slowTest, [TEST_RUNTIME_TOOL]],
  [RULE_IDS.noProductionRuntime, [TEST_RUNTIME_TOOL]],
  [RULE_IDS.typeOnlyProductionDependency, [TEST_RUNTIME_TOOL]],
  [RULE_IDS.publicAlternativeBypass, ['entry-points']],
  [RULE_IDS.unusedProp, [STRUCTURE_TOOL]],
  [RULE_IDS.unusedOption, [STRUCTURE_TOOL]],
  [RULE_IDS.testOnlyExport, [DEAD_CODE_TOOL, COUPLING_TOOL]],
  [RULE_IDS.sharedUsedByOneFeature, [COUPLING_TOOL]],
  [RULE_IDS.featureInternalImport, [COUPLING_TOOL]],
  [RULE_IDS.sharedImportsFeature, [COUPLING_TOOL]],
  [RULE_IDS.featureCycle, [COUPLING_TOOL]],
  [RULE_IDS.packageCycle, [COUPLING_TOOL]],
  [RULE_IDS.foreignFeaturePersistence, [COUPLING_TOOL, STRUCTURE_TOOL]],
  ...Object.values(DOMAIN_RULE_IDS).map((rule): [string, string[]] => [rule, [COUPLING_TOOL]]),
  [RULE_IDS.duplicateDefinition, [STRUCTURE_TOOL, FACTS_TOOL]],
  [RULE_IDS.siblingCopyEdit, [STRUCTURE_TOOL, FACTS_TOOL]],
  [RULE_IDS.nearDuplicate, [STRUCTURE_TOOL, FACTS_TOOL]],
  [RULE_IDS.decidedCondition, [STRUCTURE_TOOL, FACTS_TOOL]],
  [RULE_IDS.duplicateBranch, [STRUCTURE_TOOL, FACTS_TOOL]],
  [RULE_IDS.resultSlip, [STRUCTURE_TOOL, FACTS_TOOL]],
  [RULE_IDS.integerSlip, [STRUCTURE_TOOL, FACTS_TOOL]],
  [RULE_IDS.shorterCondition, [STRUCTURE_TOOL, FACTS_TOOL]],
  [RULE_IDS.exportedNameCollision, [STRUCTURE_TOOL, FACTS_TOOL]],
  [RULE_IDS.parallelModules, [STRUCTURE_TOOL, FACTS_TOOL]],
  [RULE_IDS.repeatedKeyTable, [STRUCTURE_TOOL, FACTS_TOOL]],
  [RULE_IDS.repeatedFormat, [STRUCTURE_TOOL]],
  [RULE_IDS.restatedList, [STRUCTURE_TOOL]],
  [RULE_IDS.secondLibrary, [STRUCTURE_TOOL]],
  [RULE_IDS.helperCopy, [STRUCTURE_TOOL]],
  [RULE_IDS.restatedSchema, [STRUCTURE_TOOL]],
  [RULE_IDS.repeatedHookLogic, [STRUCTURE_TOOL]],
  [RULE_IDS.repeatedBlock, [STRUCTURE_TOOL]],
  [RULE_IDS.repeatedCondition, [STRUCTURE_TOOL]],
  [RULE_IDS.repeatedConversion, [STRUCTURE_TOOL]],
  [RULE_IDS.listItemFetch, [STRUCTURE_TOOL]],
  [RULE_IDS.undefinedClientEnv, [STRUCTURE_TOOL]],
  [RULE_IDS.serverActionWithoutAuth, [STRUCTURE_TOOL]],
  [RULE_IDS.requestWithoutRoute, [STRUCTURE_TOOL]],
  [RULE_IDS.stalePropCopy, [STRUCTURE_TOOL]],
  [RULE_IDS.lossyJsonType, [STRUCTURE_TOOL]],
  [RULE_IDS.failedReadAsEmpty, [STRUCTURE_TOOL]],
  [RULE_IDS.rescannedStreamText, [STRUCTURE_TOOL]],
  [RULE_IDS.workOutlivesTimeout, [STRUCTURE_TOOL]],
  [RULE_IDS.hiddenJobFailure, [STRUCTURE_TOOL]],
  [RULE_IDS.unchangedSearchInLoop, [STRUCTURE_TOOL]],
  [RULE_IDS.skippedRequestValidation, [STRUCTURE_TOOL]],
  [RULE_IDS.overwrittenOptionalSpread, [STRUCTURE_TOOL]],
  [RULE_IDS.overwrittenMerge, [STRUCTURE_TOOL]],
  [RULE_IDS.unroundedCents, [STRUCTURE_TOOL]],
  [RULE_IDS.ignoredFalsyValue, [STRUCTURE_TOOL]],
  [RULE_IDS.paymentAmountFromRequest, [STRUCTURE_TOOL]],
  [RULE_IDS.unverifiedTokenTrusted, [STRUCTURE_TOOL]],
  [RULE_IDS.queryOutsideTransaction, [STRUCTURE_TOOL]],
  [RULE_IDS.skippedMonth, [STRUCTURE_TOOL]],
  [RULE_IDS.lostStoredUpdate, [STRUCTURE_TOOL]],
  [RULE_IDS.storedSecretInResponse, [STRUCTURE_TOOL]],
  [RULE_IDS.conflictingDefault, [STRUCTURE_TOOL]],
  [RULE_IDS.unreadSetting, [STRUCTURE_TOOL]],
  [RULE_IDS.libraryCopy, [STRUCTURE_TOOL]],
  [RULE_IDS.redefinedLibraryComponent, [STRUCTURE_TOOL]],
  [RULE_IDS.newIconAsset, [STRUCTURE_TOOL]],
  [RULE_IDS.componentStoryMissing, [STRUCTURE_TOOL]],
  [RULE_IDS.javascriptInTypescriptProject, [STRUCTURE_TOOL]],
  ...Object.values(DESIGN_RULE_IDS).map((rule): [string, string[]] => [
    rule,
    [STRUCTURE_TOOL, FACTS_TOOL],
  ]),
  [RULE_IDS.docCommentContent, [FACTS_TOOL]],
  ...CODING_STANDARDS_RULES.map((rule): [string, string[]] => [rule, [CODING_STANDARDS_TOOL]]),
  ...DEPENDENCY_RULES.map((rule): [string, string[]] => [rule, ['dependency-architecture']]),
]);

const PREFIXED_RULE_TOOLS = CODING_STANDARDS_RULE_PREFIXES.map((prefix): [string, string[]] => [
  prefix,
  [CODING_STANDARDS_TOOL],
]);

export function toolsOf(rule: string): string[] | undefined {
  return (
    RULE_TOOLS.get(rule) ?? PREFIXED_RULE_TOOLS.find(([prefix]) => rule.startsWith(prefix))?.[1]
  );
}

const TYPESCRIPT_TOOLS = [
  STRUCTURE_TOOL,
  REPOSITORY_HYGIENE_TOOL,
  CHANGE_HISTORY_TOOL,
  'crap',
  'coverage',
  MUTATION_TOOL,
  DUPLICATES_TOOL,
  COUPLING_TOOL,
  DEAD_CODE_TOOL,
  TEST_RUNTIME_TOOL,
  'entry-points',
  CODING_STANDARDS_TOOL,
  'dependency-architecture',
];
const SHARED_TOOLS = [
  STRUCTURE_TOOL,
  TEST_RUNTIME_TOOL,
  REPOSITORY_HYGIENE_TOOL,
  CHANGE_HISTORY_TOOL,
];
const JVM_ANALYZER_TOOLS = [
  ...SHARED_TOOLS,
  'crap',
  'jacoco',
  'pit',
  DUPLICATES_TOOL,
  COUPLING_TOOL,
  FACTS_TOOL,
];

export const PRESET_TOOLS: Readonly<Record<PresetId, readonly string[]>> = {
  typescript: TYPESCRIPT_TOOLS,
  javascript: TYPESCRIPT_TOOLS,
  java: JVM_ANALYZER_TOOLS,
  kotlin: JVM_ANALYZER_TOOLS,
  python: [
    ...SHARED_TOOLS,
    'crap',
    'coverage-py',
    MUTMUT_TOOL,
    DUPLICATES_TOOL,
    COUPLING_TOOL,
    FACTS_TOOL,
  ],
  go: [...SHARED_TOOLS, FACTS_TOOL],
  rust: [STRUCTURE_TOOL, REPOSITORY_HYGIENE_TOOL, CHANGE_HISTORY_TOOL],
};
