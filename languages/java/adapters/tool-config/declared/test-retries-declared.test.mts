import { describe, expect, it } from 'vitest';
import {
  TESTS,
  declaredToolNotices,
  readDeclaredBuild,
  sourceOf,
  testRetryDeclarations,
  testRetryValues,
} from './test-support/declared-views.mts';

const buildOf = (files: Readonly<Record<string, string>>) => readDeclaredBuild(sourceOf(files));
const declarationsOf = (files: Readonly<Record<string, string>>) =>
  testRetryDeclarations(buildOf(files)).map(({ setting, value, file, conditional }) => ({
    setting,
    value,
    file,
    ...(conditional === true ? { conditional } : {}),
  }));

const GROOVY = `plugins { id 'java'; id 'org.gradle.test-retry' version '1.6.0' }
test { retry { maxRetries = 3; failOnPassedAfterRetry = true } }
`;
const KOTLIN = `develocity { testRetry { maxRetries.set(2) } }
test { retry { maxRetries = findProperty("retries") as Int } }
`;
const POM = `<project><build><plugins>
<plugin><artifactId>maven-surefire-plugin</artifactId>
<configuration><rerunFailingTestsCount>2</rerunFailingTestsCount></configuration></plugin>
<plugin><artifactId>maven-failsafe-plugin</artifactId>
<configuration><rerunFailingTestsCount>\${failsafe.retries}</rerunFailingTestsCount></configuration></plugin>
</plugins></build>
<properties><failsafe.retries>4</failsafe.retries>
<surefire.rerunFailingTestsCount>1</surefire.rerunFailingTestsCount></properties>
</project>`;

describe('the test retries a build declares', () => {
  it('reads maxRetries of the test-retry plugin and of Develocity', () => {
    expect(declarationsOf({ 'build.gradle': GROOVY })).toEqual([
      { setting: 'maxRetries', value: 3, file: 'build.gradle' },
    ]);
    expect(declarationsOf({ 'build.gradle.kts': KOTLIN })).toEqual([
      { setting: 'maxRetries', value: 2, file: 'build.gradle.kts' },
      { setting: 'maxRetries', value: undefined, file: 'build.gradle.kts' },
    ]);
  });

  it('reads rerunFailingTestsCount of surefire and failsafe, and their properties', () => {
    expect(declarationsOf({ 'pom.xml': POM })).toEqual([
      { setting: 'surefire.rerunFailingTestsCount', value: 2, file: 'pom.xml' },
      { setting: 'failsafe.rerunFailingTestsCount', value: 4, file: 'pom.xml' },
      { setting: 'surefire.rerunFailingTestsCount', value: 1, file: 'pom.xml' },
    ]);
  });

  it('takes the highest value per setting and skips what it cannot read or what is conditional', () => {
    const declarations = declarationsOf({ 'build.gradle.kts': KOTLIN, 'pom.xml': POM });

    expect(testRetryValues(declarations)).toEqual({
      maxRetries: 2,
      'surefire.rerunFailingTestsCount': 2,
      'failsafe.rerunFailingTestsCount': 4,
    });
    expect(
      testRetryValues([
        { setting: 'maxRetries', value: 5, conditional: true, file: 'build.gradle' },
      ]),
    ).toEqual({});
  });

  it('rejects a count above 10', () => {
    expect(() =>
      testRetryValues([{ setting: 'maxRetries', value: 11, file: 'build.gradle' }]),
    ).toThrow('maxRetries in build.gradle is 11: it must be a whole number from 0 to 10');
  });

  it.each([
    [['project'], { maxRetries: 3 }],
    [['project', 'nitpicker'], { maxRetries: 3 }],
    [['nitpicker', 'project'], {}],
  ])('lets the ordering %j decide whether the values apply', (precedence, expected) => {
    const layers = { usesProject: true, nitpickerFirst: precedence[0] === 'nitpicker' };

    expect(
      TESTS.choice(buildOf({ 'build.gradle': GROOVY }), { layers, root: '' }).arguments,
    ).toEqual(expected);
  });

  it('is a tool error to name the project without a retry in the build', () => {
    expect(() =>
      TESTS.choice(buildOf({ 'build.gradle': "plugins { id 'java' }" }), {
        layers: { nitpickerFirst: false },
        root: '',
      }),
    ).toThrow('"tools.tests.precedence" lists "project" but test retries in the build');
  });

  it('says what it ignored without the opt-in, only for a retry above zero', () => {
    const source = sourceOf({ 'build.gradle': GROOVY });

    expect(declaredToolNotices({}, source)).toEqual([
      'Ignoring the test retry settings in build.gradle; opt in with "tools": { "tests": { "precedence": ["project", "nitpicker"] } }',
    ]);
    expect(
      declaredToolNotices({}, sourceOf({ 'build.gradle': 'test { retry { maxRetries = 0 } }' })),
    ).toEqual([]);
  });
});

describe('the notice about test retries', () => {
  const build = (gradle: string) => ({ 'build.gradle': gradle });
  const notices = (files: Readonly<Record<string, string>>, precedence: string[]) =>
    declaredToolNotices({ tools: { tests: { precedence } } }, sourceOf(files));
  const CONDITIONAL_RETRY = 'test { retry { if (ci) { maxRetries = 2 } } }\n';

  it('names a retry declared under a condition, which the run does not apply', () => {
    expect(declarationsOf(build(CONDITIONAL_RETRY))).toEqual([
      { setting: 'maxRetries', value: 2, file: 'build.gradle', conditional: true },
    ]);
    expect(notices(build(CONDITIONAL_RETRY), ['project'])).toEqual([
      expect.stringMatching(/not applied from your build: maxRetries 2 \(build\.gradle\)$/u),
    ]);
  });

  it('says nothing when every retry applies, or when nitpicker is first', () => {
    expect([
      notices(build('test { retry { maxRetries = 2 } }\n'), ['project']),
      notices(build(CONDITIONAL_RETRY), ['nitpicker', 'project']),
    ]).toEqual([[], []]);
  });

  it('reads no retries from a pom that sets none or is not XML', () => {
    const poms = ['<project><artifactId>a</artifactId></project>', '<project><build></project>'];

    expect(poms.map((pom) => declarationsOf({ 'pom.xml': pom }))).toEqual([[], []]);
  });
});
