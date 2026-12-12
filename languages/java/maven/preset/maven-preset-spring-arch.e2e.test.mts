import { spawnSync } from 'node:child_process';
import { readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { parseFinding } from '../../../../core/diff/comparison/finding-schema.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../shared/values/readers.mts';
import type { JavaFinding } from '../../adapters/typed/java-values.mts';
import { collectJavaFindings } from '../../adapters/java-diff.mts';
import { INIT_SCRIPT } from '../../catalog/java-build.mts';
import {
  SPRING_ARCH_FIXTURE,
  SPRING_ARCH_ROLES,
  SPRING_ARCH_VIOLATIONS,
} from '../../adapters/spring/__tests__/spring-arch-project.mts';
import { writeSpringRoles } from '../../catalog/settings/spring-roles.mts';
import {
  useMavenPresetProject,
  enabled,
  gradle,
  maven,
  fixtures,
  copyOf,
} from '../__tests__/maven-preset-project.mts';
import {
  archUnitPath,
  springArchPaths,
  springArchRanOn,
} from '../../builds/spring-arch/test-support/spring-arch-paths.mts';

const DDD_ONLY_FIXTURE = path.join(SPRING_ARCH_FIXTURE, '..', 'ddd-only-project');
const SPRING_LAYOUT_FINDINGS = [
  'src/main/java/shop/Helper.java Helper',
  'src/main/java/shop/adapter/in/web/PaymentController.java PaymentController|adapter',
  'src/main/java/shop/adapter/out/persistence/PaymentJpaAdapter.java PaymentJpaAdapter|adapter',
  'src/main/java/shop/application/port/in/PayUseCase.java PayUseCase|application',
  'src/main/java/shop/application/port/out/PaymentStore.java PaymentStore|application',
  'src/main/java/shop/application/service/PayService.java PayService|application',
  'src/main/java/shop/domain/model/Payment.java Payment|domain',
  'src/main/java/shop/exception/OrderNotFound.java OrderNotFound|exception',
  'src/main/java/shop/service/Legacy.java Legacy|service',
  'src/main/java/shop/util/Strings.java Strings|util',
];
const SPRING_TEST_PLACEMENT_FINDINGS = [
  'src/test/java/shop/OrderFlowTest.java',
  'src/test/java/shop/orders/ComposedTest.java',
  'src/test/java/shop/orders/ExtendedTest.java',
  'src/test/java/shop/orders/InheritedTest.java',
  'src/test/java/shop/orders/RepositoryTest.java',
];

function rulePaths(findings: readonly JavaFinding[], rule: string) {
  return findings.filter((finding) => finding.rule === rule).map((finding) => finding.path);
}

function withoutRunnableTests(root: string) {
  const tests = path.join(root, 'src/test/java');
  for (const entry of readdirSync(tests, { recursive: true, withFileTypes: true })) {
    const file = path.join(entry.parentPath, entry.name);
    if (entry.isFile()) {
      writeFileSync(file, readFileSync(file, 'utf8').replaceAll(/^\s*@Test\r?\n/gmu, ''));
    }
  }
}

function readReport(root: string, directory: string, name: string) {
  return parseJson(readFileSync(path.join(root, directory, 'nitpicker', name), 'utf8'));
}

function runSpringArchTask(root: string) {
  const roles = writeSpringRoles(SPRING_ARCH_ROLES, root);
  const result = spawnSync(
    gradle,
    [
      '--console=plain',
      '--quiet',
      '-I',
      INIT_SCRIPT,
      `-Pnitpicker.spring.roles=${String(roles)}`,
      'nitpickerSpringArch',
    ],
    { cwd: root, encoding: 'utf8', timeout: 180_000, env: archUnitPath(process.env).environment },
  );
  if (result.status !== 0) {
    throw new Error(`Gradle nitpickerSpringArch failed: ${result.stderr}`);
  }
}

describe.skipIf(!enabled)('Spring architecture rules on Maven builds', () => {
  useMavenPresetProject();
  it.each(springArchPaths(process.env))(
    'reports on $name the Spring architecture violations ArchUnit reports on Gradle',
    ({ name, environment }) => {
      const gradleProject = copyOf(SPRING_ARCH_FIXTURE);
      const mavenProject = copyOf(SPRING_ARCH_FIXTURE, path.join(fixtures, 'spring-arch'));
      for (const file of ['build.gradle', 'settings.gradle']) {
        rmSync(path.join(mavenProject, file));
      }
      for (const root of [gradleProject, mavenProject]) {
        withoutRunnableTests(root);
      }
      runSpringArchTask(gradleProject);
      const findings = collectJavaFindings(mavenProject, {
        maven,
        policy: { springRoles: SPRING_ARCH_ROLES },
        environment,
      });
      const fromMaven = readReport(mavenProject, 'target', 'spring-arch.json');
      const manifest = readReport(mavenProject, 'target', 'manifest.json');

      expect([
        springArchRanOn(path.join(gradleProject, 'build', 'nitpicker')),
        springArchRanOn(path.join(mavenProject, 'target', 'nitpicker')),
      ]).toEqual(['ArchUnit', name]);
      expect(fromMaven).toEqual(readReport(gradleProject, 'build', 'spring-arch.json'));
      expect(
        listOf(fieldOf(fromMaven, 'violations')).map(
          (entry) =>
            `${textOf(fieldOf(entry, 'rule'))} ${textOf(fieldOf(entry, 'className'))} ${textOf(fieldOf(entry, 'detail'))}`,
        ),
      ).toEqual(SPRING_ARCH_VIOLATIONS);
      expect([
        fieldOf(manifest, 'spring'),
        fieldOf(manifest, 'springArch'),
        fieldOf(manifest, 'runsFailsafe'),
      ]).toEqual([true, true, false]);
      expect(
        findings
          .filter((finding) => finding.rule === 'spring-layout')
          .map((finding) => `${finding.path} ${finding.identity}`),
      ).toEqual(SPRING_LAYOUT_FINDINGS);
      expect(rulePaths(findings, 'spring-test-placement')).toEqual(SPRING_TEST_PLACEMENT_FINDINGS);
      expect(() => findings.map((finding) => parseFinding(finding))).not.toThrow();
      expect(rulePaths(findings, 'spring-feature-boundary')).toEqual([
        'src/main/java/shop/billing/BillingService.java',
        'src/main/java/shop/billing/Invoices.java',
      ]);
    },
    180_000,
  );

  it.each(springArchPaths(process.env))(
    'runs on $name the aggregate rules on a jMolecules module without Spring, and no Spring rule',
    ({ name, environment }) => {
      const mavenProject = copyOf(DDD_ONLY_FIXTURE, path.join(fixtures, 'ddd-only'));
      for (const file of ['build.gradle', 'settings.gradle']) {
        rmSync(path.join(mavenProject, file));
      }
      const findings = collectJavaFindings(mavenProject, { maven, policy: {}, environment });
      const manifest = readReport(mavenProject, 'target', 'manifest.json');

      expect(springArchRanOn(path.join(mavenProject, 'target', 'nitpicker'))).toBe(name);
      expect([fieldOf(manifest, 'spring'), fieldOf(manifest, 'springArch')]).toEqual([false, true]);
      expect(
        findings
          .filter((finding) => finding.tool === 'archunit')
          .map((finding) => `${finding.rule} ${finding.path} ${finding.identity}`),
      ).toEqual([
        'ddd-aggregate-reference src/main/java/sales/Order.java Order|Customer',
        'ddd-aggregate-reference src/main/java/sales/Wishlist.java Wishlist|Product',
      ]);
    },
    180_000,
  );
});
