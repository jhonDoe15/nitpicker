import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { INIT_SCRIPT as INIT_SCRIPT_UNTYPED } from '../../../catalog/java-build.mts';
import { machineMemory } from '../../../../../shared/processes/machine-capacity.mts';

// Gradle starts its Checkstyle workers with a 512 MB heap, which overrides the tool-slot share the
// other tool JVMs get through JDK_JAVA_OPTIONS: the Checkstyle tasks take that share as maxHeapSize.
const INIT_SCRIPT: string = INIT_SCRIPT_UNTYPED;
const enabled = process.env['NITPICKER_JAVA_E2E'] === '1';
const gradle = process.env['NITPICKER_GRADLE'] ?? 'gradle';
const fixture = path.resolve(import.meta.dirname, '../../fixtures/guards-project');
const MIB = 1024 * 1024;
// One Gradle run of the fixture.
const RUN_TIMEOUT_MS = 180_000;
const SLOT_PERCENT = 12.5;
// The JVM sizes MaxRAMPercentage from at most its default MaxRAM.
const DEFAULT_MAX_RAM = 128 * 1024 * MIB;
const HEAP_FILE = 'build/checkstyle-heap.txt';
const PRINT_HEAP = `
tasks.register('printCheckstyleHeap') {
    doLast {
        file('${HEAP_FILE}').with {
            parentFile.mkdirs()
            text = String.valueOf(tasks.named('checkstyleMain').get().maxHeapSize.orNull)
        }
    }
}
`;
const temporary: string[] = [];

// The checkstyleMain heap of a run of the fixture with these Java options and extra build text, or
// Gradle's output when the run failed.
function checkstyleHeap(javaOptions: string | undefined, extra = ''): string {
  const root = path.join(mkdtempSync(path.join(tmpdir(), 'nitpicker-checkstyle-heap-')), 'guards');
  temporary.push(path.dirname(root));
  cpSync(fixture, root, { recursive: true });
  const build = path.join(root, 'build.gradle');
  writeFileSync(build, readFileSync(build, 'utf8') + PRINT_HEAP + extra);
  const environment = Object.fromEntries(
    Object.entries(process.env).filter(([name]) => name !== 'JDK_JAVA_OPTIONS'),
  );
  const result = spawnSync(
    gradle,
    ['--console=plain', '--no-configuration-cache', '-I', INIT_SCRIPT, 'printCheckstyleHeap'],
    {
      cwd: root,
      encoding: 'utf8',
      timeout: RUN_TIMEOUT_MS,
      env:
        javaOptions === undefined ? environment : { ...environment, JDK_JAVA_OPTIONS: javaOptions },
    },
  );
  return result.status === 0
    ? readFileSync(path.join(root, HEAP_FILE), 'utf8')
    : `Gradle failed: ${result.stdout}${result.stderr}`;
}

afterAll(() => {
  for (const directory of temporary.splice(0)) {
    rmSync(directory, { recursive: true, force: true });
  }
});

describe.skipIf(!enabled)('the heap of the Checkstyle tasks in a Gradle run', () => {
  it(
    'is the tool-slot share of memory that JDK_JAVA_OPTIONS gives the other tool JVMs',
    () => {
      const memory = Math.min(machineMemory(), DEFAULT_MAX_RAM);
      const share = Math.floor((memory * SLOT_PERCENT) / 100 / MIB);

      expect(checkstyleHeap(`-XX:MaxRAMPercentage=${String(SLOT_PERCENT)} -XX:GCTimeRatio=4`)).toBe(
        `${String(share)}m`,
      );
    },
    RUN_TIMEOUT_MS,
  );

  it(
    'is the heap the user set in JDK_JAVA_OPTIONS, which wins over MaxRAMPercentage as in the JVM',
    () => {
      expect(
        checkstyleHeap(`-Xmx700m -XX:MaxRAMPercentage=${String(SLOT_PERCENT)} -XX:GCTimeRatio=4`),
      ).toBe('700m');
    },
    RUN_TIMEOUT_MS,
  );

  it(
    'is the heap the user set in JDK_JAVA_OPTIONS also when MaxRAMPercentage comes first',
    () => {
      expect(checkstyleHeap('-XX:MaxRAMPercentage=50.0 -Xmx700m -XX:GCTimeRatio=4')).toBe('700m');
    },
    RUN_TIMEOUT_MS,
  );

  it(
    "stays Gradle's own when JDK_JAVA_OPTIONS sets no ceiling",
    () => {
      expect(checkstyleHeap('-XX:GCTimeRatio=4')).toBe('null');
    },
    RUN_TIMEOUT_MS,
  );

  it(
    "stays Gradle's own without JDK_JAVA_OPTIONS",
    () => {
      expect(checkstyleHeap(undefined)).toBe('null');
    },
    RUN_TIMEOUT_MS,
  );

  it(
    "stays the build's own when it sets one",
    () => {
      expect(
        checkstyleHeap(
          '-Xmx700m',
          "tasks.withType(Checkstyle).configureEach { maxHeapSize = '300m' }\n",
        ),
      ).toBe('300m');
    },
    RUN_TIMEOUT_MS,
  );
});
