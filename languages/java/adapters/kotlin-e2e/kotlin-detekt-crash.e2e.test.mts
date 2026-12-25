import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import {
  commitBranch,
  diffOf,
  initializeProject,
  kotlinE2eEnabled,
  type DiffResult,
  type KotlinProject,
  removeProject,
  writeAll,
  git,
} from './__tests__/kotlin-e2e-project.mts';

const BUILD_TIMEOUT_MS = 600_000;
const BROKEN = 'src/main/kotlin/broken';
const CRASHES_DETEKT = {
  [`${BROKEN}/Config.kt`]: 'package probe\n\nclass Config<S : Any, P : Any>\n',
  [`${BROKEN}/Session.kt`]: `package probe

inline fun <reified S : Any, reified P : Any> session(configure: Config<S, P>.() -> Unit) {
    println(configure)
}
`,
  [`${BROKEN}/Use.kt`]: `import probe.*

fun use() {
    install(Authentication) {
        session<String> {
            call.respond(Unit)
        }
    }
}
`,
};
const module = (name: string): Record<string, string> => ({
  [`${name}/build.gradle.kts`]: `plugins { kotlin("jvm") }
kotlin { sourceSets.main { kotlin.exclude("broken/**") } }
`,
  [`${name}/src/main/kotlin/${name}/Kept.kt`]: `package ${name}\n\nfun kept(): Int = 1\n`,
});

describe.skipIf(!kotlinE2eEnabled)('Kotlin preset when a detekt rule crashes', () => {
  let project: KotlinProject;
  let result: DiffResult;

  beforeAll(() => {
    project = initializeProject();
    writeAll(project, {
      'settings.gradle.kts': 'rootProject.name = "demo"\ninclude("first", "second", "third")\n',
      ...module('first'),
      ...module('second'),
      ...module('third'),
    });
    git(project, 'add', '-A');
    git(project, 'commit', '-q', '-m', 'three modules');
    commitBranch(project, 'crash', {
      ...Object.fromEntries(
        Object.entries(CRASHES_DETEKT).map(([file, text]) => [`first/${file}`, text]),
      ),
    });
    result = diffOf(project, 'crash');
  }, BUILD_TIMEOUT_MS);

  afterAll(() => {
    removeProject(project);
  });

  it('leaves the crashed rule out of that module and reports it', () => {
    const detekt = [...result.newFindings, ...result.unchangedFindings].filter(
      ({ tool }) => tool === 'detekt',
    );

    expect(result.failed).toBe(true);
    expect(
      detekt.filter(({ rule }) => rule === 'rule-crashed').map(({ message }) => message),
    ).toEqual([
      expect.stringContaining(
        "In module first, detekt's IgnoredReturnValue rule crashed on Use.kt",
      ),
    ]);
    expect(detekt.map(({ path }) => path)).toContain('first/src/main/kotlin/first/Kept.kt');
  });
});
