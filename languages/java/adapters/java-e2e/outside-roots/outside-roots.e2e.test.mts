import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { collectJavaReport } from '../../java-diff.mts';

const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const SHARED = 'shared-testing/support/src/main/java';
const ORDERS = 'src/main/java/demo/Orders.java';

const FILES: Readonly<Record<string, string>> = {
  'services/orders/settings.gradle': "rootProject.name = 'orders'\n",
  'services/orders/build.gradle':
    "plugins { id 'java' }\nrepositories { mavenCentral() }\napply from: '../../build-logic/shared.gradle'\n",
  'build-logic/shared.gradle': `sourceSets.main.java.srcDir(rootDir.toPath().resolve('../../${SHARED}').toFile())\n`,
  [`services/orders/${ORDERS}`]:
    'package demo;\n\npublic final class Orders {\n  private int unused;\n\n  private Orders() {}\n}\n',
  [`${SHARED}/demo/support/StubClock.java`]:
    'package demo.support;\n\npublic class StubClock {\n  private int unused;\n\n' +
    '  public boolean same(String a, String b) {\n    return a == b;\n  }\n}\n\n' +
    'class Helper {\n  StubClock clock;\n}\n',
};

describe.skipIf(!enabled)(
  'a Gradle build that adds a source folder outside the project folder',
  () => {
    let root: string | undefined;
    let report: ReturnType<typeof collectJavaReport>;

    beforeAll(() => {
      root = mkdtempSync(path.join(tmpdir(), 'nitpicker-outside-root-'));
      for (const [file, text] of Object.entries(FILES)) {
        mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
        writeFileSync(path.join(root, file), text);
      }
      report = collectJavaReport(path.join(root, 'services/orders'), {
        gradle,
        policy: { preset: 'java' },
      });
    }, 300_000);

    afterAll(() => {
      if (root !== undefined) {
        rmSync(root, { recursive: true, force: true });
      }
    });

    it('runs every tool on the folders inside it, with no tool error', () => {
      const findings = report.findings.map(({ tool, rule, path: file, classification }) => ({
        finding: `${tool} ${rule} ${file}`,
        classification,
      }));

      expect(findings.filter(({ classification }) => classification === 'tool-error')).toEqual([]);
      expect(
        findings
          .map(({ finding }) => finding)
          .filter((finding) => finding.startsWith('pmd UnusedPrivateField ')),
      ).toEqual([`pmd UnusedPrivateField ${ORDERS}`]);
      expect(report.findings.filter(({ path: file }) => /StubClock|Helper/u.test(file))).toEqual(
        [],
      );
    });

    it('names the folder it left out in a run note', () => {
      expect(report.runNotes?.filter(({ tool }) => tool === 'java')).toEqual([
        {
          tool: 'java',
          message:
            `The source folder ../../${SHARED} is outside the project folder, so the source tools did not ` +
            'check its files; move it inside, or run nitpicker from a folder that contains it, to check them.',
        },
      ]);
    });
  },
);
