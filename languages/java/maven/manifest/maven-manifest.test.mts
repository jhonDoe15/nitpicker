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
    const [app] = answeredModules(
      { projectRoot: '/p', modules: [moduleOf(fields)], others: [], run },
      {},
    );
    if (app === undefined) {
      throw new Error('no module');
    }
    const pinned = readPinnedTools();

    const manifest = moduleManifest({ module: app.module, classpaths: app.classpaths, pinned });
    const maven = moduleManifest({
      module: { ...app.module, answered: undefined },
      classpaths: app.classpaths,
      pinned,
    });

    expect([manifest['unrunTestSourceSets'], maven['unrunTestSourceSets']]).toEqual([
      unrun,
      undefined,
    ]);
  },
);
