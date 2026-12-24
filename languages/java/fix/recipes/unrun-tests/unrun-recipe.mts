import type { FixRecipe, RecipeFix } from '../../../../../core/fix/typed/fix-types.mts';
import { TEST_DECLARATION } from '../../../adapters/test-runtime/test-markers.mts';
import { isAbstract } from '../../../adapters/test-runtime/test-sources.mts';
import { exceptedOf, GENERATED } from '../logic/tree-fix-recipe.mts';
import { projectTexts } from '../source/project-sources.mts';
import { gradleFix, type GradleGroup, type Planned, type TestClassFile } from './gradle-task.mts';
import { COLLECTED_NAME, FAILSAFE_NAME, mavenRename, simpleName } from './maven-rename.mts';
import { textOf } from '../../../../../shared/values/readers.mts';

type Module = { readonly prefix: string; readonly set: string };
type ModuleClass = TestClassFile & { readonly module: Module };
type Reader = (name: string) => string | undefined;

const RULE = 'test-runtime/test-not-run';
const TEST_FILE = /^((?:.*\/)?)src\/([^/]+)\/(?:java|kotlin|groovy)\/.+\.java$/u;
const GRADLE_FILES = ['build.gradle.kts', 'build.gradle'];

function moduleOf(name: string): Module | undefined {
  const found = TEST_FILE.exec(name);
  return found === null ? undefined : { prefix: textOf(found[1]), set: textOf(found[2]) };
}

function isTestClass({ path, text }: TestClassFile): boolean {
  return TEST_DECLARATION.test(text) && !isAbstract(text, simpleName(path));
}

function noteOf(file: string, declined: string): string {
  return `${RULE} in ${file}:1: left as is, ${declined}`;
}

function gradleGroups(
  classes: readonly ModuleClass[],
  read: Reader,
  scripts: readonly { readonly path: string; readonly text: string }[],
): GradleGroup[] {
  const grouped = Map.groupBy(
    classes.filter(({ module }) => !['main', 'test'].includes(module.set)),
    ({ module }) => `${module.prefix}\0${module.set}`,
  );
  return [...grouped.values()].flatMap((group) =>
    group.slice(0, 1).flatMap((first) =>
      GRADLE_FILES.flatMap((name) => {
        const buildFile = `${first.module.prefix}${name}`;
        const buildText = read(buildFile);
        return buildText === undefined ? [] : [{ buildFile, buildText }];
      })
        .slice(0, 1)
        .map((build) => ({
          ...build,
          set: first.module.set,
          first,
          classes: group,
          scripts: scripts.filter(({ path }) => path !== build.buildFile).map(({ text }) => text),
        })),
    ),
  );
}

export const unrunTestsRecipe: FixRecipe = {
  id: 'java-unrun-tests',
  rules: [{ tool: 'test-runtime', rule: 'test-not-run' }],
  presets: ['java'],
  scope: 'project',
  safety: 'review',
  plan({ files, read, projectRoot, inputs }) {
    if (read === undefined || projectRoot === undefined) {
      return { fixes: [] };
    }
    const isExcepted = exceptedOf(inputs);
    const classes = files
      .flatMap((file): ModuleClass[] => {
        const module = moduleOf(file.path);
        const skipped = GENERATED.test(file.path) || isExcepted(RULE, file.path);
        return module === undefined || skipped ? [] : [{ ...file, module }];
      })
      .filter(isTestClass);
    const maven = classes.filter(
      ({ path, module }) =>
        module.set === 'test' &&
        FAILSAFE_NAME.test(simpleName(path)) &&
        !COLLECTED_NAME.test(simpleName(path)) &&
        read(`${module.prefix}pom.xml`) !== undefined &&
        !GRADLE_FILES.some((name) => read(`${module.prefix}${name}`) !== undefined),
    );
    const texts = classes.length === 0 ? [] : projectTexts(projectRoot, read);
    const failsafeBuilt = texts.some(
      ({ path, text }) => /(?:^|\/)pom\.xml$/u.test(path) && /failsafe|surefire/u.test(text),
    );
    const scripts = texts.filter(({ path }) => /\.(?:gradle|kts)$/u.test(path));
    const planned: { readonly file: string; readonly result: Planned }[] = [
      ...maven.map((file) => ({
        file: file.path,
        result: mavenRename({
          file,
          texts,
          failsafeBuilt,
        }),
      })),
      ...gradleGroups(classes, read, scripts).map((group) => ({
        file: group.first.path,
        result: gradleFix(group),
      })),
    ];
    const fixes: RecipeFix[] = planned.flatMap(({ result }) =>
      'fix' in result ? [result.fix] : [],
    );
    const notes = planned.flatMap(({ file, result }) =>
      'declined' in result && result.declined !== '' ? [noteOf(file, result.declined)] : [],
    );
    return { fixes, notes };
  },
};
