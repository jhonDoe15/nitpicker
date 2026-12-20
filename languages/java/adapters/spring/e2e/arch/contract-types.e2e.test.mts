import { spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { INIT_SCRIPT } from '../../../../catalog/java-build.mts';
import { SPRING_ARCH_REPORT } from '../../../spring-arch/spring-arch.mts';
import {
  featureFaceMatcher,
  readSpringArchFindings,
} from '../../__tests__/spring-arch-project.mts';
import {
  skipWithoutSpringArchEngine,
  springArchEngineMissing,
  springArchRanOnEngine,
} from '../../../../builds/spring-arch/test-support/spring-arch-paths.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const fixture = path.resolve(import.meta.dirname, '../../../fixtures/contracts-project');
const REPORT = path.join('build', 'nitpicker', SPRING_ARCH_REPORT);

function runRules(projectRoot: string, properties: readonly string[]): boolean {
  const result = spawnSync(
    gradle,
    ['--console=plain', '--quiet', '-I', INIT_SCRIPT, ...properties, 'nitpickerSpringArch'],
    { cwd: projectRoot, encoding: 'utf8', timeout: 170_000, env: process.env },
  );
  if (result.status !== 0) {
    throw new Error(`Gradle failed: ${result.stderr}`);
  }
  return existsSync(path.join(projectRoot, REPORT));
}

describe.skipIf(!enabled)('Contract rules on a Java project without Spring on the engine', () => {
  let projectRoot: string | undefined;
  let ranWithoutFeatureFolders: boolean | undefined;

  beforeAll(() => {
    if (springArchEngineMissing(process.env)) {
      return;
    }
    projectRoot = path.join(mkdtempSync(path.join(tmpdir(), 'nitpicker-contracts-')), 'contracts');
    cpSync(fixture, projectRoot, { recursive: true });
    ranWithoutFeatureFolders = runRules(projectRoot, []);
    runRules(projectRoot, ['-Pnitpicker.featureFolders=true']);
  }, 300_000);

  afterAll(() => {
    if (projectRoot !== undefined) {
      rmSync(path.dirname(projectRoot), { recursive: true, force: true });
    }
  });

  it('runs the rules only when the head checkout has a feature folder', (context) => {
    skipWithoutSpringArchEngine(context, process.env);
    expect(ranWithoutFeatureFolders).toBe(false);
  });

  it('reports the public classes directly in a feature folder, leaving web entry points to their frameworks', (context) => {
    skipWithoutSpringArchEngine(context, process.env);
    expect(springArchRanOnEngine(path.join(String(projectRoot), 'build', 'nitpicker'))).toBe(true);
    const findings = readSpringArchFindings(path.join(String(projectRoot), 'build', 'nitpicker'), {
      resolvePath: (className) => `src/main/java/${className.replaceAll('.', '/')}.java`,
      spring: false,
      demoModule: false,
      isFeatureFace: featureFaceMatcher({ layout: {}, modulePath: '' }),
    });

    expect(findings.map(({ path: file, identity }) => `${file} ${identity}`)).toEqual([
      'src/main/java/com/acme/features/orders/OrderHttp.java OrderHttp|open:Connection',
      'src/main/java/com/acme/features/orders/OrderHttp.java OrderHttp|write:HttpServletResponse',
      'src/main/java/com/acme/features/orders/OrderResource.java OrderResource|export:ResultSet',
      'src/main/java/com/acme/features/orders/OrderStore.java OrderStore|connections:Connection',
      'src/main/java/com/acme/features/orders/OrderStore.java OrderStore|first:DataSource',
    ]);
  });
});
