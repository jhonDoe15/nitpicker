import {
  CLOCK_RULE,
  CONTROL_FLOW_RULE,
  DISABLED_RULE,
  DROPPED_RULE,
  ESCAPING_RULE,
  FLOAT_EQUALITY_RULE,
  FOCUSED_RULE,
  GLOBAL_STATE_RULE,
  HONESTY_RULES,
  MESSAGE_RULE,
  PER_TEST_START_RULE,
  RANDOM_RULE,
  RETRY_RULE,
  REVIEW_TOOL,
  SHARED_STATE_RULE,
  WEAK_RULE,
} from '../../../../catalog/kotlin/rules/review-rule-names.mts';
import { symlinkSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../../core/diff/git/test-support/git-repository.mts';
import { routeOf, run, type RuleFinding } from '../test-support/facts.mts';
import { JUNIT_HEAD } from '../test-support/sources.mts';
import { testHonestyFindings } from './test-honesty.mts';

const { temporaryRoot } = useGitFixtures();

function projectWith(files: Record<string, string>): string {
  const root = temporaryRoot('nitpicker-kotlin-honesty-');
  writeFiles(root, files);
  return root;
}

function findingsOf(
  root: string,
  testRoots = ['src/test/kotlin'],
  contextRoots: string[] = [],
): RuleFinding[] {
  return run((_files: never, options: { finding: unknown }): unknown => {
    const found: unknown = Reflect.apply(testHonestyFindings, undefined, [
      { projectRoot: root, testRoots, contextRoots, finding: options.finding },
    ]);
    return found;
  }, []);
}

const SKIPPED = `${JUNIT_HEAD}class OrderTest {
    @Test
    @Disabled("later")
    fun first() { assertEquals(1, 1) }

    @Test
    fun second() {
        if (ready) assertEquals(1, 1)
    }

    @Test
    fun third() {
        CoroutineScope(Dispatchers.IO).launch { run() }
        assertEquals(1, 1)
    }
}
`;

describe('testHonestyFindings', () => {
  it('reports each rule as a pmd finding with a stable identity and the exception route', () => {
    const root = projectWith({ 'src/test/kotlin/OrderTest.kt': SKIPPED });

    const findings = findingsOf(root);

    expect(findings.map(({ rule, identity, location }) => [rule, identity, location.line])).toEqual(
      [
        [DISABLED_RULE, 'DisabledTest:OrderTest.first', 11],
        [CONTROL_FLOW_RULE, 'AssertionInControlFlow:OrderTest.second:if', 16],
        [ESCAPING_RULE, 'CoroutineEscapesTest:OrderTest.third:launch', 21],
      ],
    );
    expect(findings[0]).toEqual({
      tool: REVIEW_TOOL,
      rule: DISABLED_RULE,
      path: 'src/test/kotlin/OrderTest.kt',
      identity: 'DisabledTest:OrderTest.first',
      symbol: 'OrderTest.first',
      location: { line: 11 },
      message: findings[0]?.message,
      classification: 'enforceable',
    });
    expect(typeof findings[0]?.message).toBe('string');
    expect(routeOf(findings[0]?.message ?? '')).toBe(
      'If this is intended, add {"rule":"pmd/DisabledTest","paths":["src/test/kotlin/OrderTest.kt"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
    expect(HONESTY_RULES).toEqual([
      DISABLED_RULE,
      FOCUSED_RULE,
      RETRY_RULE,
      PER_TEST_START_RULE,
      CONTROL_FLOW_RULE,
      ESCAPING_RULE,
      FLOAT_EQUALITY_RULE,
      WEAK_RULE,
      DROPPED_RULE,
      MESSAGE_RULE,
      GLOBAL_STATE_RULE,
      CLOCK_RULE,
      RANDOM_RULE,
      'NetworkInTest',
      SHARED_STATE_RULE,
    ]);
  });

  it('reports a retry in a config file that holds no test', () => {
    const root = projectWith({
      'src/test/kotlin/ProjectConfig.kt': `package demo

import io.kotest.core.config.AbstractProjectConfig

object ProjectConfig : AbstractProjectConfig() {
    override val retries: Int? = 2
}
`,
    });

    const findings = findingsOf(root);

    expect(findings.map(({ rule, identity, location }) => [rule, identity, location.line])).toEqual(
      [[RETRY_RULE, 'RetryInTest:ProjectConfig:retries', 6]],
    );
    expect(routeOf(findings[0]?.message ?? '')).toBe(
      'If this is intended, add {"rule":"pmd/RetryInTest","paths":["src/test/kotlin/ProjectConfig.kt"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    );
  });

  it('keeps the identity when code above the finding moves it to another line', () => {
    const before = findingsOf(projectWith({ 'src/test/kotlin/OrderTest.kt': SKIPPED }));
    const moved = SKIPPED.replace(
      'class OrderTest {',
      '// a note\n// another note\nclass OrderTest {',
    );

    const after = findingsOf(projectWith({ 'src/test/kotlin/OrderTest.kt': moved }));

    expect(after.map(({ identity }) => identity)).toEqual(before.map(({ identity }) => identity));
    expect(after.map(({ location }) => location.line)).not.toEqual(
      before.map(({ location }) => location.line),
    );
  });

  it('numbers repeats of one finding in a test', () => {
    const text = `${JUNIT_HEAD}class OrderTest {
    @Test
    fun twice() {
        if (a) assertEquals(1, 1)
        if (b) assertEquals(2, 2)
    }
}
`;

    const findings = findingsOf(projectWith({ 'src/test/kotlin/OrderTest.kt': text }));

    expect(findings.map(({ identity }) => identity)).toEqual([
      'AssertionInControlFlow:OrderTest.twice:if',
      'AssertionInControlFlow:OrderTest.twice:if#2',
    ]);
  });

  it('reads every test root once, skips generated files and non-Kotlin sources, and tolerates a missing root', () => {
    const root = projectWith({
      'src/test/kotlin/OrderTest.kt': SKIPPED,
      'src/integrationTest/kotlin/Generated.kt': `// @generated\n${SKIPPED}`,
      'src/test/kotlin/Notes.txt': SKIPPED,
    });

    const findings = findingsOf(root, [
      'src/test/kotlin',
      'src/test/kotlin',
      'src/integrationTest/kotlin',
      'src/missing/kotlin',
    ]);

    expect(findings.map(({ path: file }) => file)).toEqual(
      Array(3).fill('src/test/kotlin/OrderTest.kt'),
    );
  });

  it('finds a Main dispatcher rule in a shared module and needs the test class to apply it', () => {
    function delaying(member: string): string {
      return `${JUNIT_HEAD}class ClockTest {
${member}    @Test
    fun main() = runTest {
        withContext(Dispatchers.Main) { delay(500) }
    }
}
`;
    }
    const rule = `class MainRule : TestWatcher() {
    override fun starting(description: Description) { Dispatchers.setMain(StandardTestDispatcher()) }
}
`;
    function withRule(member: string): string {
      return projectWith({
        'src/test/kotlin/ClockTest.kt': delaying(member),
        'test-utils/src/main/kotlin/MainRule.kt': rule,
      });
    }
    const contextRoots = ['test-utils/src/main/kotlin'];

    expect(findingsOf(withRule(''), ['src/test/kotlin'], contextRoots)).toHaveLength(1);
    expect(
      findingsOf(
        withRule('    @get:Rule val main = MainRule()\n'),
        ['src/test/kotlin'],
        contextRoots,
      ),
    ).toEqual([]);
  });

  it('is empty without test roots', () => {
    expect(findingsOf(projectWith({}), [])).toEqual([]);
  });
});

describe('a Kotlin context file without any marker', () => {
  it('leaves the findings as they are', () => {
    const root = projectWith({
      'src/test/kotlin/OrderTest.kt': SKIPPED,
      'test-utils/src/main/kotlin/Helper.kt': 'class Helper\n',
    });

    expect(findingsOf(root, ['src/test/kotlin'], ['test-utils/src/main/kotlin'])).toEqual(
      findingsOf(root),
    );
  });
});

describe('a Kotlin test file that cannot be read', () => {
  it('reports the readable files only', () => {
    const root = projectWith({ 'src/test/kotlin/OrderTest.kt': SKIPPED });
    symlinkSync('missing.kt', path.join(root, 'src/test/kotlin/GoneTest.kt'));

    expect([...new Set(findingsOf(root).map((found) => found.path))]).toEqual([
      'src/test/kotlin/OrderTest.kt',
    ]);
  });
});
