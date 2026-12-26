import { KOTLIN_REVIEW_EXCEPTION_RULES } from '../catalog/kotlin/rules/kotlin-rule-list.mts';
import {
  DISABLED_RULE,
  FOCUSED_RULE,
  CONTROL_FLOW_RULE,
  ESCAPING_RULE,
  REVIEW_TOOL,
} from '../catalog/kotlin/rules/review-rule-names.mts';
import { readFileSync } from 'node:fs';
import { textOf } from '../../../shared/values/readers.mts';
import { asSentence, ruleEntry } from '../../../shared/reference/entry.mts';
import { counterpartsOf } from '../../../shared/reference/counterparts.mts';
import { guideCell, optionalGuideCell } from '../../../shared/reference/build/guide-tables.mts';
import type { RuleEntry } from '../../../shared/reference/typed/entry-types.mts';
import { springMessage } from '../adapters/kotlin/review-rules/spring/spring-messages.mts';
import { JVM_ANALYZERS, JVM_BUILDS } from './catalog-rules.mts';
import { ESCAPING_MESSAGE } from '../adapters/kotlin/review-rules/tests/coroutines/escapes/escaping-launches.mts';
import { CONTROL_FLOW_MESSAGE } from '../adapters/kotlin/review-rules/tests/honesty/flow/assertion-flow.mts';
import { DISABLED_MESSAGE } from '../adapters/kotlin/review-rules/tests/honesty/skipped-tests.mts';
import { FOCUSED_MESSAGE } from '../adapters/kotlin/review-rules/tests/honesty/focused-tests.mts';

const GRADLE_DIRECTORY = new URL('../gradle/', import.meta.url);
const KOTLIN_GUIDE = 'docs/kotlin-preset.md';
const JAVA_GUIDE = 'docs/java-preset.md';
const KOTLIN_REVIEW_MESSAGES: Record<string, string> = {
  [ESCAPING_RULE]: ESCAPING_MESSAGE,
  [CONTROL_FLOW_RULE]: CONTROL_FLOW_MESSAGE,
  [DISABLED_RULE]: DISABLED_MESSAGE,
  [FOCUSED_RULE]: FOCUSED_MESSAGE,
};
const NITPICKER_RULESET = 'pmd-ruleset.xml';
type Optional<Value> = Value | undefined;
type OwnRuleset = { file: string; scope: string; spring?: Optional<boolean> };
export type OwnPmdRule = { rule: string; scope: string; spring: boolean; message: string };

const MAIN_SOURCES_ONLY = 'Main sources only.';
const TEST_SOURCES_ONLY = 'Test sources only.';
const OWN_RULESETS: OwnRuleset[] = [
  { file: NITPICKER_RULESET, scope: 'Main and test sources.' },
  { file: 'pmd-main-ruleset.xml', scope: MAIN_SOURCES_ONLY },
  { file: 'pmd-test-ruleset.xml', scope: TEST_SOURCES_ONLY },
  {
    file: 'spring-ruleset.xml',
    scope: 'Main sources of a project with Spring on the compile classpath.',
    spring: true,
  },
  {
    file: 'spring-test-ruleset.xml',
    scope: 'Test sources of a project with Spring on the compile classpath.',
    spring: true,
  },
  {
    file: 'reactor-ruleset.xml',
    scope: 'Main sources of a project with Reactor on the compile classpath.',
  },
  { file: 'rules/guards-ruleset.xml', scope: MAIN_SOURCES_ONLY },
  { file: 'rules/test-honesty-ruleset.xml', scope: TEST_SOURCES_ONLY },
];
const ENGINE_OWN_RULES: OwnPmdRule[] = [
  {
    rule: 'GitWithInheritedEnvironmentInTest',
    scope: TEST_SOURCES_ONLY,
    spring: false,
    message:
      'Remove every GIT_ variable from the process builder before starting git in another folder. Under a git hook, GIT_DIR makes the command write to the repository the hook runs in.',
  },
  {
    rule: 'ReflectionOnPrivateMemberInTest',
    scope: 'Test sources only, read against the classes of the same run.',
    spring: false,
    message:
      'Test the class through a method callers use, or move the hidden logic into a class of its own with its own interface. A test that reaches a private member by reflection keeps the class from changing behind its interface.',
  },
  {
    rule: 'LiveScheduledJobInTest',
    scope:
      'Test sources only: `@SpringBootTest` classes, read against the main sources and the `application*` files.',
    spring: true,
    message:
      'Keep the timers off in tests: put @EnableScheduling behind a property that the test settings set to false, or give the job a long interval and initial delay there. The test runs a @Scheduled job by hand while the timer of the same context runs it too: the timer can take the rows first, or hold them while this run passes them over, so the test fails by timing.',
  },
  {
    rule: 'UnawaitedAsyncVerificationInTest',
    scope:
      'Test sources only: `@SpringBootTest` classes, read against the main sources of the module.',
    spring: true,
    message:
      'Wait for the work: verify(mock, timeout(..)), or after(..) for never(). The code under test calls the verified method only from work it hands to another thread, so a verify that does not wait can run before that work does: the test fails by timing, and never() passes without checking anything.',
  },
  {
    rule: 'HandBuiltBean',
    scope: 'Main sources: `new` on a Spring component of the build.',
    spring: true,
    message:
      'Inject the bean: a copy built with new has no injected fields, no lifecycle callbacks and no proxy, so annotations such as @Transactional do nothing.',
  },
  {
    rule: 'SelfBuiltClient',
    scope: 'Main sources: Spring stereotype classes.',
    spring: true,
    message:
      'Take the client as a constructor parameter: one built inside the class cannot be replaced by a test or configured by the application.',
  },
  {
    rule: 'HttpClientWithoutBootBuilder',
    scope: 'Main sources of a Spring Boot application with Actuator or a tracing bridge.',
    spring: true,
    message:
      'Build the client from the injected RestClient.Builder, WebClient.Builder or RestTemplateBuilder: a client from a static factory gets no observation, customizer or configured timeout, so its calls are missing from metrics and traces. Only Spring-managed classes and @Bean methods are checked, and a file that sets observation or client customizers itself is left alone.',
  },
  {
    rule: 'SpringSecurityShadowedMatcher',
    scope: MAIN_SOURCES_ONLY,
    spring: true,
    message:
      'Spring Security applies the first matcher that matches a request, so for a path that an earlier rule of the same chain already matches, the later rule never applies and its access is not enforced. Put the narrower rule first. Only paths written as literals or constants of the same file are compared.',
  },
  {
    rule: 'ConfigurationPropertiesNotValidated',
    scope: MAIN_SOURCES_ONLY,
    spring: true,
    message:
      'Add @Validated to the class. Spring Boot checks the constraints of a @ConfigurationProperties class only when it is @Validated, so without it the application starts with a blank secret or an out-of-range number.',
  },
  {
    rule: 'NestedConstraintsNotCascaded',
    scope: MAIN_SOURCES_ONLY,
    spring: true,
    message:
      'Add @Valid to the field, or to the element type of the list. Validation goes into a nested object only where @Valid is written, so its constraints are never checked.',
  },
  {
    rule: 'ValidationProviderMissing',
    scope: MAIN_SOURCES_ONLY,
    spring: true,
    message:
      'Add spring-boot-starter-validation. If a provider is there but for the other namespace (javax or jakarta), drop its pinned version. The annotations alone check nothing: Spring looks for a Bean Validation provider such as Hibernate Validator when it starts, and without one it goes on and ignores every @Valid and @Validated.',
  },
  {
    rule: 'ServiceConstraintsNotValidated',
    scope: MAIN_SOURCES_ONLY,
    spring: true,
    message:
      'Add @Validated to the class. Spring validates the arguments of a bean method only for a @Validated bean, so without it these constraints are never checked.',
  },
  {
    rule: 'BypassedCollaborator',
    scope: MAIN_SOURCES_ONLY,
    spring: false,
    message:
      "Use the collaborator the class is given instead of the ambient one, so that what the caller passes in, a test's fake included, applies to every call. It covers a clock, a random source, an executor, an HTTP client and a JSON mapper that arrive through a constructor, a record or field injection. It does not report clock reads in a class that compares or subtracts them, a new client or mapper that is kept or configured before use, or a collaborator that the class checks for null.",
  },
  {
    rule: 'ThreadLocalNeverRemoved',
    scope: 'Main sources only, every main file of a module read together.',
    spring: false,
    message:
      "Remove the value when the work that set it ends: call remove() in a finally block around that work, or in the afterCompletion callback of the interceptor that set it. The project sets this ThreadLocal and never removes it, so a pooled thread keeps the value for the next request or task, and the value's class loader cannot be unloaded. A per-thread cache belongs in ThreadLocal.withInitial with no set. An exception fits a value meant to live as long as a thread the project starts and ends itself.",
  },
];
const CATEGORY_BLOCK = /<rule\s+ref="category\/java\/\w+\.xml">([\s\S]*?)<\/rule>/gu;
const EXCLUDED_RULE = /<exclude\s+name="(\w+)"/gu;
const NAMED_REFERENCE = /<rule\s+ref="category\/java\/\w+\.xml\/(\w+)"/gu;
const OWN_RULE = /<rule\s+name="(\w+)"[^>]*?\smessage="([^"]*)"/gu;
const ENTITIES: Record<string, string> = {
  '&quot;': '"',
  '&lt;': '<',
  '&gt;': '>',
  '&apos;': "'",
  '&amp;': '&',
};
const ENTITY = /&(?:quot|lt|gt|apos|amp);/gu;
const QUOTED_BRACE = /'(\{|\})'/gu;
const DOUBLED_QUOTE = /''/gu;

function readRuleset(file: string): string {
  return readFileSync(new URL(file, GRADLE_DIRECTORY), 'utf8');
}

function messageText(raw: string): string {
  return raw
    .replaceAll(ENTITY, (entity) => String(ENTITIES[entity]))
    .replaceAll(QUOTED_BRACE, '$1')
    .replaceAll(DOUBLED_QUOTE, "'");
}

function matchesOf(expression: RegExp, text: string): RegExpExecArray[] {
  return [...text.matchAll(expression)];
}

export function leftOutPmdRules(): string[] {
  const ruleset = readRuleset(NITPICKER_RULESET);
  const excluded = matchesOf(CATEGORY_BLOCK, ruleset).flatMap(([, body]) =>
    matchesOf(EXCLUDED_RULE, textOf(body)).map((match) => textOf(match[1])),
  );
  const named = new Set(
    OWN_RULESETS.flatMap(({ file }) =>
      matchesOf(NAMED_REFERENCE, readRuleset(file)).map((match) => textOf(match[1])),
    ),
  );
  return excluded.filter((rule) => !named.has(rule));
}

export function ownPmdRules(): OwnPmdRule[] {
  return [
    ...OWN_RULESETS.flatMap(({ file, scope, spring }) =>
      matchesOf(OWN_RULE, readRuleset(file)).map(([, rule, message]) => ({
        rule: textOf(rule),
        scope,
        spring: spring === true,
        message: messageText(textOf(message)),
      })),
    ),
    ...ENGINE_OWN_RULES,
  ];
}

export function ownPmdEntry({ rule, scope, spring, message }: OwnPmdRule): RuleEntry {
  const flags = optionalGuideCell(JAVA_GUIDE, `pmd/${rule}`, 'flags');
  return ruleEntry({
    tool: 'pmd',
    rule,
    page: 'java-pmd-nitpicker',
    analyzers: JVM_ANALYZERS,
    builds: JVM_BUILDS,
    summary: flags === undefined ? message : asSentence(flags),
    why: spring
      ? "One of nitpicker's Spring rules: it names the one form Spring code should take, and runs only when Spring is on the compile classpath."
      : 'A PMD rule nitpicker defines: it names one allowed form where the language offers several, and reports the other forms.',
    ...(flags === undefined ? {} : { allowed: message }),
    ...(springMessage(rule) === undefined
      ? {}
      : { [flags === undefined ? 'messageIn' : 'allowedIn']: { kotlin: springMessage(rule) } }),
    scope,
    exception: { key: 'exceptions', rule: `pmd/${rule}` },
    ...(counterpartsOf(`pmd/${rule}`).length === 0 ? {} : { docs: counterpartsOf(`pmd/${rule}`) }),
  });
}

export function kotlinReviewEntries(known: Set<string>): RuleEntry[] {
  const prefix = `${REVIEW_TOOL}/`;
  return KOTLIN_REVIEW_EXCEPTION_RULES.filter((id) => id.startsWith(prefix) && !known.has(id)).map(
    (id) =>
      ruleEntry({
        tool: REVIEW_TOOL,
        rule: id.slice(prefix.length),
        page: 'kotlin-nitpicker',
        analyzers: { kotlin: ['kotlin'] },
        builds: JVM_BUILDS,
        summary: asSentence(guideCell(KOTLIN_GUIDE, id.slice(prefix.length), 'flags')),
        why: 'One of the review rules of the Kotlin preset, a scan of the Kotlin sources on the Node side; it prints as a PMD rule, like the Java rules it mirrors.',
        ...(KOTLIN_REVIEW_MESSAGES[id.slice(prefix.length)] === undefined
          ? {}
          : { allowed: KOTLIN_REVIEW_MESSAGES[id.slice(prefix.length)] }),
        exception: { key: 'exceptions', rule: id },
        docs: [{ label: 'Kotlin preset guide', path: KOTLIN_GUIDE, anchor: 'review-rules' }],
      }),
  );
}
