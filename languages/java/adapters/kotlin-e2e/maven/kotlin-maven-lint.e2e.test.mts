import path from 'node:path';
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import {
  resolveProjectHeadPolicy,
  withHeadPolicy,
} from '../test-support/views/kotlin-e2e-views.mts';
import { BAD } from '../test-support/kotlin-lint-data.mts';
import {
  BAD_BRANCH_FINDINGS,
  BAD_DETEKT_FINDINGS,
  BAD_KTLINT_RULES,
  LEGACY_FINDINGS,
  useKotlinLintProject,
} from '../__tests__/kotlin-lint-project.mts';
import {
  fromTool,
  git,
  initializeMavenProject,
  kotlinE2eEnabled,
  kotlinPolicy,
  kotlinPolicyWithProjectDetekt,
  kotlinSources,
  ktlintOf,
  ktlintRules,
  mavenDiffRunner,
  summarize,
} from './__tests__/kotlin-maven-project.mts';
import { collectJavaFindings } from '../test-support/views/kotlin-e2e-views.mts';
import type { KotlinProject } from '../__tests__/kotlin-e2e-project.mts';
import { loadLanguages } from '../../../../../core/languages/language-table.mts';

await loadLanguages(['java']);

const maven = process.env['NITPICKER_MAVEN'];
const mavenDiffOf = mavenDiffRunner(maven);

const SPOTLESS_KTFMT = `<plugin>
  <groupId>com.diffplug.spotless</groupId>
  <artifactId>spotless-maven-plugin</artifactId>
  <version>2.44.0</version>
  <configuration>
    <java><googleJavaFormat><style>GOOGLE</style></googleJavaFormat></java>
    <kotlin><ktfmt><style>KOTLINLANG</style></ktfmt></kotlin>
  </configuration>
</plugin>`;

const BOUND_CHECKS = `<plugin>
  <groupId>com.github.gantsign.maven</groupId>
  <artifactId>ktlint-maven-plugin</artifactId>
  <version>3.5.0</version>
  <configuration>
    <sourceRoots><sourceRoot>\${project.basedir}/src/main/kotlin</sourceRoot></sourceRoots>
  </configuration>
  <executions>
    <execution><id>lint</id><phase>validate</phase><goals><goal>check</goal></goals></execution>
  </executions>
</plugin>
<plugin>
  <groupId>com.github.ozsie</groupId>
  <artifactId>detekt-maven-plugin</artifactId>
  <version>1.23.8</version>
  <executions>
    <execution><id>detect</id><phase>validate</phase><goals><goal>check</goal></goals></execution>
  </executions>
</plugin>`;

function mavenLintBranches(project: KotlinProject) {
  const pom = readFileSync(path.join(project.root, 'pom.xml'), 'utf8');
  return {
    'no-formatter': {
      [`${kotlinSources}/Bad.kt`]: BAD,
      '.editorconfig': undefined,
      'pom.xml': pom.replace(
        '</properties>',
        '<formatter>com.facebook:ktfmt</formatter><ktlint.rules>ktlint</ktlint.rules></properties>',
      ),
    },
    'bound-checks': {
      [`${kotlinSources}/Bad.kt`]: BAD,
      'pom.xml': pom.replace('<plugins>', `<plugins>${BOUND_CHECKS}`),
    },
    'ktfmt-named': {
      [`${kotlinSources}/Bad.kt`]: BAD,
      'pom.xml': pom.replace('<plugins>', `<plugins>${SPOTLESS_KTFMT}`),
    },
  };
}

describe.skipIf(!kotlinE2eEnabled)('Kotlin preset on Maven: detekt, ktlint and ktfmt', () => {
  const fixture = useKotlinLintProject({
    initialize: initializeMavenProject,
    branches: mavenLintBranches,
  });
  it('passes a tested Kotlin change and keeps the legacy detekt finding baselined when its line moves', () => {
    const result = mavenDiffOf(fixture.project, 'clean');

    expect(result.failed).toBe(false);
    expect(summarize(result.newEnforceable)).toEqual([]);
    expect(fromTool(result.newFindings, 'jacoco')).toEqual(['jacoco line-coverage Farewell.kt']);
    expect(fromTool(result.unchangedFindings, 'detekt')).toEqual(LEGACY_FINDINGS);
  });
  it('fails new detekt and ktlint findings (ktlint detected from .editorconfig) in Kotlin code', () => {
    const result = mavenDiffOf(fixture.project, 'violation');

    expect(result.failed).toBe(true);
    expect(fromTool(result.newEnforceable, 'detekt')).toEqual([...BAD_DETEKT_FINDINGS].sort());
    expect(fromTool(result.newEnforceable, 'jacoco')).toEqual(BAD_BRANCH_FINDINGS);
    expect(ktlintRules(result.newEnforceable)).toEqual(BAD_KTLINT_RULES);
    expect(fromTool(result.unchangedFindings, 'detekt')).toEqual(LEGACY_FINDINGS);
    expect(fromTool(result.unchangedFindings, 'ktlint')).toEqual([]);
    expect(
      Math.min(...ktlintOf(result.newEnforceable).map(({ location }) => location?.line ?? 0)),
    ).toBe(3);
  });
  it('does not lint generated sources registered from the build directory', () => {
    const result = mavenDiffOf(fixture.project, 'clean');

    expect(
      [...result.unchangedFindings, ...result.newFindings]
        .map(({ path: file }) => file)
        .filter((file, index, files) => files.indexOf(file) === index)
        .sort(),
    ).toEqual([
      '.',
      'pom.xml',
      'src/main/java/demo/Api.java',
      'src/main/java/demo/Bridge.java',
      'src/main/kotlin/demo/Farewell.kt',
      'src/main/kotlin/demo/Greeter.kt',
      'src/main/kotlin/demo/Legacy.kt',
    ]);
  });
  it('still gates Java sources of a Kotlin module with the Java tools', () => {
    const result = mavenDiffOf(fixture.project, 'java-in-kotlin-module');

    expect(result.failed).toBe(true);
    expect(fromTool(result.newEnforceable, 'errorprone')).toEqual([
      'errorprone EmptyCatch Danger.java',
    ]);
    expect(fromTool(result.newEnforceable, 'pmd')).toEqual([]);
    expect(
      result.newEnforceable.filter((finding) =>
        ['detekt', 'ktlint', 'ktfmt'].includes(finding.tool),
      ),
    ).toEqual([]);
  });
  it("leaves the project's detekt config out unless the project is listed", () => {
    const result = mavenDiffOf(fixture.project, 'detekt-config');

    expect(fromTool(result.newEnforceable, 'detekt')).toEqual([...BAD_DETEKT_FINDINGS].sort());
  });
  it("runs detekt with the project's config laid over the defaults when the project is listed", () => {
    const result = mavenDiffOf(fixture.project, 'detekt-config', {
      policy: kotlinPolicyWithProjectDetekt,
    });

    expect(fromTool(result.newEnforceable, 'detekt')).toEqual([
      'detekt detekt.style.UnusedPrivateProperty Bad.kt',
    ]);
    expect(fromTool(result.newEnforceable, 'jacoco')).toEqual(BAD_BRANCH_FINDINGS);
    expect(ktlintRules(result.newEnforceable)).toEqual(BAD_KTLINT_RULES);
  });
  it('runs no format check for a project that only mentions a formatter in a property', () => {
    const result = mavenDiffOf(fixture.project, 'no-formatter');

    expect(fromTool(result.newEnforceable, 'detekt')).toEqual([...BAD_DETEKT_FINDINGS].sort());
    expect(result.newFindings.filter(({ tool }) => ['ktlint', 'ktfmt'].includes(tool))).toEqual([]);
  });
  it("skips the project's own ktlint and detekt checks bound to the build, which would fail it", () => {
    const result = mavenDiffOf(fixture.project, 'bound-checks');

    expect(result.failed).toBe(true);
    expect(fromTool(result.newEnforceable, 'detekt')).toEqual([...BAD_DETEKT_FINDINGS].sort());
    expect(ktlintRules(result.newEnforceable)).toEqual(BAD_KTLINT_RULES);
  });
  it('checks formatting with ktfmt when configured, accepting code in its style', () => {
    const result = mavenDiffOf(fixture.project, 'ktfmt', {
      policy: { preset: 'kotlin', kotlinFormatter: 'ktfmt' },
    });

    expect(summarize(result.newEnforceable.filter(({ tool }) => tool !== 'pit'))).toEqual(
      [...BAD_DETEKT_FINDINGS, ...BAD_BRANCH_FINDINGS, 'ktfmt format Bad.kt'].sort(),
    );
    expect([...new Set(fromTool(result.newEnforceable, 'pit'))]).toEqual([
      'pit mutant-nocoverage Bad.kt',
      'pit mutant-nocoverage Meta.kt',
    ]);
    expect(fromTool(result.unchangedFindings, 'ktfmt')).toEqual(
      ['Greeter', 'GreeterTest', 'Legacy'].map((name) => `ktfmt format ${name}.kt`),
    );
  });
  it('detects ktfmt from the Spotless Kotlin step of the effective POM, next to a Java formatter', () => {
    git(fixture.project, 'checkout', '-q', 'ktfmt-named');
    const head = resolveProjectHeadPolicy(kotlinPolicy, fixture.project.root, { maven });
    const findings = collectJavaFindings(fixture.project.root, {
      maven,
      policy: withHeadPolicy(kotlinPolicy, head),
    });
    const formats = findings
      .filter(({ rule }) => rule === 'format')
      .map(({ tool, path: file }) => `${tool} format ${path.basename(file)}`);

    expect(head['kotlin']).toEqual({
      formatter: 'ktfmt',
      build: 'maven',
      ktfmtStyle: 'kotlinlang',
    });
    expect(formats).toEqual(['ktfmt format Bad.kt']);
  });
  it('gates a Kotlin-only module, where the Java tools have nothing to analyze', () => {
    const result = mavenDiffOf(fixture.kotlinOnlyProject, 'kotlin-only-violation');

    expect(fromTool(result.newEnforceable, 'detekt')).toEqual([...BAD_DETEKT_FINDINGS].sort());
    expect(ktlintRules(result.newEnforceable)).toEqual(BAD_KTLINT_RULES);
    expect(fromTool(result.unchangedFindings, 'detekt')).toEqual(LEGACY_FINDINGS);
    expect(result.newEnforceable.filter(({ tool }) => ['pmd', 'spotbugs'].includes(tool))).toEqual(
      [],
    );
  });
});
