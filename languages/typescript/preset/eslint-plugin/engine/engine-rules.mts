import type { EngineRule } from './typed/rule-facts.mts';
import { loggerShapesFact } from './library-facts/logger-shapes-fact.mts';
import { validationPhraseFact } from './library-facts/validation-phrase-fact.mts';
import { COMPOSITION_ROOT_RULES } from './composition-root-rules.mts';
import { MODULE_ENGINE_RULES } from './module-rules/module-rule-facts.mts';
import { REACT_ENGINE_RULES } from './react-rules/react-engine-rules.mts';
import { RUNTIME_ENGINE_RULES } from './runtime-rules.mts';
import { jsonFacts, optionFacts, testRootOf } from './fact-builders.mts';
import { productionModulePath } from '../test-isolation/production-source.mts';
import { stylesheetSpecifier as untypedStylesheetSpecifier } from '../../layout.mts';
import { isBrowserTestModule } from '../rules/analysis/test-code-analysis.mts';
import {
  isExemptPath,
  reachesProduction,
} from '../rules/test-runtime/assertions/test-must-use-production-runtime.mts';
import { vocabularyOf } from '../rules/runner-apis/runner-option.mts';
import { readLayout } from '../rules/typed/policy-views.mts';
import path from 'node:path';
import { featureOf } from '../rules/contracts/contract-infrastructure-type.mts';
import { TEST_SOURCES } from './facts/test-sources-fact.mts';
import { joinsFact } from './facts/joins-fact.mts';
import { hasGlobalTrimmer } from '../rules/request-text/global-trimmer.mts';
import { projectSourceMatches } from '../rules/react/support/package-facts.mts';
import { centralHandler } from '../rules/react/mutations/react-mutation-drops-failure.mts';
import { runnerWords, TEST_ENGINE_RULES } from './test-rules/test-rule-facts.mts';
import { VALUE_ENGINE_RULES } from './value-rules/value-engine-rules.mts';
import { IDIOM_ENGINE_RULES } from './idiom-rules/idiom-engine-rules.mts';
import { LOGIC_ENGINE_RULES } from './logic-rules/logic-engine-rules.mts';
import { ATOMIC_UPDATES } from './logic-rules/atomic-updates.mts';

const stylesheetSpecifier: RegExp = untypedStylesheetSpecifier;

const TYPED = { needs: 'types' } as const;
const EFFECTS: EngineRule = { ...TYPED, ...TEST_SOURCES };

function isProductionSource(relative: string): boolean {
  const layout = readLayout();
  return !(
    layout.isTestPath(relative) ||
    layout.isTestFile(relative) ||
    layout.isFixturePath(relative) ||
    layout.isGeneratedPath(relative)
  );
}

export const ENGINE_PLUGIN_RULES: ReadonlyMap<string, EngineRule> = new Map<string, EngineRule>([
  [
    'contract-infrastructure-type',
    { ...TYPED, facts: (filename) => ({ feature: featureOf(filename) }) },
  ],
  ['exhaustive-union-predicate', TYPED],
  ['handler-entity-type', TYPED],
  ['hover-test-needs-keyboard', {}],
  ['no-accumulator-concat', TYPED],
  ['no-ambiguous-lookup-key', TYPED],
  ['no-add-only-collection', {}],
  ['no-array-spread-arguments', TYPED],
  ['no-assertion-in-loop', { facts: jsonFacts('assertionFunctionNames') }],
  ['no-blank-number-coercion', TYPED],
  ['no-btoa-on-runtime-text', {}],
  ['no-cache-after-guard-fallback', {}],
  ['no-cache-write-in-transaction', {}],
  ['no-case-mismatched-lookup', {}],
  ['no-case-mixed-header-merge', {}],
  ['no-case-sensitive-path-compare', {}],
  ['no-check-then-write', { facts: jsonFacts('orms', 'opensTransactions') }],
  ['no-chunkwise-stream-text', TYPED],
  [
    'no-copied-constant',
    {
      facts: (_filename, _options, { root }) => ({ root }),
      conditions: {
        'production-source': isProductionSource,
        'non-production-source': (value) => !isProductionSource(value),
      },
    },
  ],
  ['no-copy-pasted-tests', { facts: runnerWords('eachCase') }],
  ['no-disabled-tls-verification', {}],
  ['no-directory-passing-existence-check', {}],
  ['no-double-decode', {}],
  ['no-dropped-delegate-result', TYPED],
  ['no-dataloader-batch-mismatch', {}],
  ['no-dynamic-import-of-path', {}],
  ['no-eager-relation', {}],
  ['no-error-response-without-status', {}],
  ['no-empty-every-signal', TYPED],
  ['no-expanding-replacement-string', TYPED],
  ['no-external-executables-in-unit-tests', {}],
  [
    'no-internal-module-mocks',
    {
      conditions: {
        'production-module': (value, filename) =>
          productionModulePath(value, filename) !== undefined,
      },
    },
  ],
  ['no-falsy-default', TYPED],
  ['no-git-repository-per-test', { facts: runnerWords('sharedSetupHook') }],
  ['no-hardcoded-secret', {}],
  ['no-forwarding-method-alias', TYPED],
  ['no-forwarding-wrapper', TYPED],
  ['no-in-presence-check', TYPED],
  ['no-in-memory-query', {}],
  ['no-incomplete-escaping', {}],
  [
    'no-interval-polling-in-tests',
    {
      facts: (filename, options, project) => ({
        ...runnerWords('pollInstead')(filename, options, project),
        fixture: String(readLayout().isTestFixture(filename)),
      }),
    },
  ],
  ['no-listen-on-all-interfaces', {}],
  ['no-io-in-loop', EFFECTS],
  ['no-lazy-relation-in-loop', TYPED],
  ['no-lossy-utf8-decode', {}],
  ['no-malformed-query-text', {}],
  ['no-local-time-zone', TYPED],
  ['no-loaded-rows-saved-back', TYPED],
  ['no-lookup-as-presence', TYPED],
  ['no-lookup-per-element', EFFECTS],
  ['no-lossy-json-stringify', TYPED],
  ['no-many-to-many-cascade-remove', {}],
  ['no-multiple-collection-joins', { ...TYPED, facts: joinsFact }],
  ['no-mutating-method-in-domain', TYPED],
  ['no-node-process-per-test', {}],
  ['no-non-latin1-header-value', {}],
  ['no-operand-depth-recursion', {}],
  ['no-operand-slip', {}],
  ['no-orm-query-logging', {}],
  ['no-orm-schema-sync', {}],
  ['no-parameter-mutation', TYPED],
  ['no-pipe-dropping-errors', {}],
  ['no-presence-truthiness', TYPED],
  ['no-raw-http-value', {}],
  ['no-query-per-parent', EFFECTS],
  ['no-remote-call-in-transaction', EFFECTS],
  ['no-remote-call-under-lock', EFFECTS],
  ['no-retry-without-idempotency', EFFECTS],
  ['no-dual-write', EFFECTS],
  ['no-stale-retry-after-conflict', EFFECTS],
  ['no-unchecked-response-json', {}],
  ['no-unchecked-url-sink', {}],
  ['no-unencoded-url-part', {}],
  ['no-unescaped-css-selector', {}],
  ['no-unescaped-filter-value', {}],
  ['no-unescaped-html-interpolation', {}],
  ['no-unescaped-pattern-translation', {}],
  ['no-unisolated-job-loop', EFFECTS],
  ...COMPOSITION_ROOT_RULES,
  ['no-secret-in-log', {}],
  ['no-send-without-return', {}],
  ['no-server-or-worker-per-test', { facts: runnerWords('sharedSetupHook') }],
  ['no-self-recursion', {}],
  ['no-shadowed-spread-key', TYPED],
  ['no-shared-test-state', {}],
  ['no-silent-catch', {}],
  ['no-log-and-rethrow', {}],
  ['no-unhandled-request-passthrough', {}],
  ['no-moving-image-in-tests', {}],
  ['no-string-as-regex', TYPED],
  ['no-swapped-arguments', TYPED],
  [
    'no-test-helpers-in-source',
    {
      facts: (filename, options, { root }) => ({
        path: path.relative(root, filename),
        colocated: String(Reflect.get(Object(options[0]), 'colocated') === true),
        'test-root': testRootOf(options),
      }),
    },
  ],
  ['no-switched-off-tests', {}],
  ['no-unhandled-void-promise', { needs: 'types', facts: jsonFacts('runners') }],
  ['no-unindexed-foreign-key', {}],
  ['no-unfiltered-soft-delete-read', { facts: jsonFacts('orms', 'filters') }],
  ['no-unguarded-cyclic-recursion', TYPED],
  ['no-unguarded-deleted-items', TYPED],
  ['no-unguarded-json-parse', {}],
  ['no-unguarded-recursion-entry', {}],
  ['no-union-order-dependence', TYPED],
  [
    'no-unknown-in-domain',
    {
      ...TYPED,
      facts: (filename, options, project) => ({
        jsdoc: String(Reflect.get(Object(options[0]), 'jsdoc') === true),
        phrase: validationPhraseFact(filename, project),
      }),
    },
  ],
  ['no-unmapped-exception', TYPED],
  ['no-unscoped-record-access', TYPED],
  ['no-optional-orm-filter', TYPED],
  ['no-full-list-for-early-answer', TYPED],
  ['no-key-list-lookup', TYPED],
  ['no-full-split-for-first-part', TYPED],
  ['no-unatomic-writes', { facts: jsonFacts('orms', 'opensTransactions') }],
  ['no-unbounded-query-array', {}],
  ['no-unordered-query', {}],
  ['no-unowned-async-assertion', {}],
  ['no-unpaged-listing', {}],
  ['no-unresolved-relative-url', {}],
  ['no-unsafe-deserialization', { facts: optionFacts('yamlMajor') }],
  ['no-unstripped-remote-text', {}],
  ['no-uncoerced-request-input', { facts: optionFacts('castsOnly') }],
  [
    'no-untrimmed-request-text',
    { facts: (filename) => ({ 'global-trimmer': String(hasGlobalTrimmer(filename)) }) },
  ],
  ['no-slash-only-redirect-guard', {}],
  ['no-route-without-auth', { facts: jsonFacts('entries') }],
  ['no-misplaced-middleware', {}],
  ['no-sql-string-building', { facts: optionFacts('sqlLibrary') }],
  ['no-weak-hash', {}],
  ['no-unversioned-orm-entity', TYPED],
  ['no-wait-for-with-fake-timers', {}],
  ['no-whole-rows-for-one-value', TYPED],
  [
    'preserve-error-cause',
    { facts: (_filename, options) => ({ options: JSON.stringify(options[0] ?? {}) }) },
  ],
  ['react-test-no-implementation-details', {}],
  ['react-controlled-input', {}],
  ['react-effect-needs-dependencies', {}],
  ['react-field-has-label', {}],
  ['react-no-effect-data-fetching', {}],
  ['react-no-effect-derived-state', {}],
  ['react-no-effect-event-handling', {}],
  ['react-no-leaked-effect-resource', {}],
  [
    'react-mutation-drops-failure',
    {
      conditions: {
        'no-central-mutation-handler': (_value, filename) =>
          !projectSourceMatches(filename, centralHandler),
      },
    },
  ],
  ['require-client-timeout', {}],
  ['require-error-listener', {}],
  ['require-http-timeout', { facts: optionFacts('fetch', 'nodeFetchTimeout', 'projectDefaults') }],
  [
    'report-module-load-effects',
    {
      facts: (_filename, options) => ({
        'common-js-exports': String(Reflect.get(Object(options[0]), 'commonJsExports') === true),
      }),
      conditions: {
        'not-stylesheet': (value) => !stylesheetSpecifier.test(value),
      },
    },
  ],
  ['settle-pending-on-close', {}],
  [
    'strict-boolean-expressions',
    { ...TYPED, facts: (_filename, options) => ({ options: JSON.stringify(options[0] ?? {}) }) },
  ],
  [
    'structured-catch-logging',
    {
      facts: (filename, _options, project) => ({
        'logger-shapes': loggerShapesFact(filename, project),
      }),
    },
  ],
  [
    'test-must-use-production-runtime',
    {
      facts: (filename, options, { root }) => ({
        exempt: String(isExemptPath({ cwd: root, options }, filename.replaceAll('\\', '/'))),
        'helper-file': vocabularyOf({ options }).helperFile,
      }),
      conditions: {
        'not-production-runtime': (value, filename) =>
          !reachesProduction(filename.replaceAll('\\', '/'), value),
        'not-browser-test-module': (value) => !isBrowserTestModule(value),
      },
    },
  ],
  ['time-unit-mismatch', {}],
  ['no-throw', {}],
  ['no-module-level-let', {}],
  ['no-process-globals-outside-main-guard', {}],
  ...TEST_ENGINE_RULES,
  ...VALUE_ENGINE_RULES,
  ...MODULE_ENGINE_RULES,
  ...RUNTIME_ENGINE_RULES,
  ...REACT_ENGINE_RULES,
  ...IDIOM_ENGINE_RULES,
  ...LOGIC_ENGINE_RULES,
  ['require-atomic-updates', ATOMIC_UPDATES],
]);

export const PLUGIN_RULE_PREFIX = 'nitpicker/';
