import { expect, it } from 'vitest';
import { moduleOf } from '../../builds/gradle-answer/read-answer.mts';
import { answeredModuleFields } from '../../builds/gradle-answer/test-support/gradle-files.mts';
import { readPinnedTools } from '../../catalog/java-build.mts';
import { answeredModules } from '../answered/answered-modules.mts';
import { moduleManifest } from './maven-manifest.mts';

it.each([
  ['full', [{ name: 'jmh', roots: ['src/jmh/java'] }]],
  ['quick', undefined],
] as const)(
  'lists the test sets of a %s run of a Gradle module that no task runs',
  (run, unrun) => {
    const fields = answeredModuleFields('/p', {
      name: 'app',
      sets: [{ name: 'main' }, { name: 'jmh' }],
    });
    const modules = answeredModules(
      { projectRoot: '/p', modules: [moduleOf(fields)], others: [], run },
      {},
    );
    const pinned = readPinnedTools();

    const sets = modules.flatMap((app) =>
      [app.module, { ...app.module, answered: undefined }].map(
        (module) =>
          moduleManifest({ module, classpaths: app.classpaths, pinned })['unrunTestSourceSets'],
      ),
    );

    expect(sets).toEqual([unrun, undefined]);
  },
);
