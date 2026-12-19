import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { INIT_SCRIPT } from '../../../../catalog/java-build.mts';
import {
  SPRING_ARCH_FIXTURE as fixture,
  SPRING_ARCH_ROLES,
  SPRING_ARCH_VIOLATIONS,
} from '../../__tests__/spring-arch-project.mts';
import { writeSpringRoles } from '../../../../catalog/settings/spring-roles.mts';
import {
  fieldOf,
  fieldsOf,
  listOf,
  parseJson,
  textOf,
} from '../../../../../../shared/values/readers.mts';
import {
  skipWithoutSpringArchEngine,
  springArchEngineMissing,
  springArchRanOnEngine,
} from '../../../../builds/spring-arch/test-support/spring-arch-paths.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';

describe.skipIf(!enabled)('Spring architecture rules on a Spring project on the engine', () => {
  let projectRoot: string | undefined;

  beforeAll(() => {
    if (springArchEngineMissing(process.env)) {
      return;
    }
    projectRoot = path.join(mkdtempSync(path.join(tmpdir(), 'nitpicker-spring-arch-')), 'shop');
    cpSync(fixture, projectRoot, { recursive: true });
    const roles = writeSpringRoles(SPRING_ARCH_ROLES, path.dirname(projectRoot));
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
      { cwd: projectRoot, encoding: 'utf8', timeout: 180_000, env: process.env },
    );
    if (result.status !== 0) {
      throw new Error(`Gradle failed: ${result.stderr}`);
    }
  }, 300_000);

  afterAll(() => {
    if (projectRoot !== undefined) {
      rmSync(path.dirname(projectRoot), { recursive: true, force: true });
    }
  });

  it('reports exactly the violations the fixture holds and accepts its legitimate forms', (context) => {
    skipWithoutSpringArchEngine(context, process.env);
    const report = parseJson(
      readFileSync(
        path.join(String(projectRoot), 'build', 'nitpicker', 'spring-arch.json'),
        'utf8',
      ),
    );

    expect(springArchRanOnEngine(path.join(String(projectRoot), 'build', 'nitpicker'))).toBe(true);
    expect(fieldOf(report, 'root')).toBe('shop');
    expect(
      listOf(fieldOf(report, 'violations')).map((violation) => {
        const { rule, className, detail } = fieldsOf(violation);
        return `${textOf(rule)} ${textOf(className)} ${textOf(detail)}`;
      }),
    ).toEqual(SPRING_ARCH_VIOLATIONS);
  });
});

describe.skipIf(!enabled)(
  'Aggregate rules on a jMolecules project without Spring on the engine',
  () => {
    let projectRoot: string | undefined;

    beforeAll(() => {
      if (springArchEngineMissing(process.env)) {
        return;
      }
      projectRoot = path.join(mkdtempSync(path.join(tmpdir(), 'nitpicker-ddd-only-')), 'sales');
      cpSync(path.join(fixture, '..', 'ddd-only-project'), projectRoot, { recursive: true });
      const result = spawnSync(
        gradle,
        ['--console=plain', '--quiet', '-I', INIT_SCRIPT, 'nitpickerSpringArch'],
        { cwd: projectRoot, encoding: 'utf8', timeout: 180_000, env: process.env },
      );
      if (result.status !== 0) {
        throw new Error(`Gradle failed: ${result.stderr}`);
      }
    }, 300_000);

    afterAll(() => {
      if (projectRoot !== undefined) {
        rmSync(path.dirname(projectRoot), { recursive: true, force: true });
      }
    });

    it('runs only the aggregate rules for jmolecules-ddd without Spring, through subtypes, interface roots and bound type variables', (context) => {
      skipWithoutSpringArchEngine(context, process.env);
      const report = parseJson(
        readFileSync(
          path.join(String(projectRoot), 'build', 'nitpicker', 'spring-arch.json'),
          'utf8',
        ),
      );

      expect(springArchRanOnEngine(path.join(String(projectRoot), 'build', 'nitpicker'))).toBe(
        true,
      );
      expect({ root: fieldOf(report, 'root'), violations: fieldOf(report, 'violations') }).toEqual({
        root: null,
        violations: [
          {
            rule: 'ddd-aggregate-reference',
            className: 'sales.Order',
            fileName: 'Order.java',
            detail: 'sales.Customer',
          },
          {
            rule: 'ddd-aggregate-reference',
            className: 'sales.Wishlist',
            fileName: 'Wishlist.java',
            detail: 'sales.Product',
          },
        ],
      });
    });
  },
);
