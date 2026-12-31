import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../../../../../../core/test-support/temporary-roots.mts';
import { withEngineNoticesSync } from '../../../../../../shared/engine/notices/notice-scope.mts';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { gradleDesignFindings, mavenDesignFindings } from '../../design-modules.mts';
import { produceDesignFacts } from '../../producer/design-facts.mts';

const SINGLE = [{ dir: '', sourceRoots: ['src/main/java'], published: false }];
const makeRoot = temporaryRootMaker('nitpicker-design-engine-test-');

function project(): string {
  const root = makeRoot();
  mkdirSync(path.join(root, 'src/main/java'), { recursive: true });
  writeFileSync(path.join(root, 'src/main/java/A.java'), 'class A {}\n');
  return root;
}

describe('the design facts from the engine', () => {
  it('gives an empty bundle and a run note with the engine off, without starting it', () => {
    const { value, runNotes } = withEngineNoticesSync(() =>
      produceDesignFacts({
        projectRoot: project(),
        modules: SINGLE,
        environment: { NITPICKER_ENGINE: 'off' },
      }),
    );

    expect(fieldOf(value, 'callables')).toEqual([]);
    expect(runNotes.map((note) => note.message).join()).toContain('The design rules did not run');
  });

  it('fails with what the engine wrote when it cannot give the facts', () => {
    const root = project();
    const binary = path.join(root, 'nitpicker-engine');
    writeFileSync(binary, '');

    expect(() =>
      produceDesignFacts({
        projectRoot: root,
        modules: SINGLE,
        environment: { NITPICKER_ENGINE: binary },
        engine: { run: () => ({ status: 3, stdout: '', stderr: 'A.java: syntax error\n' }) },
      }),
    ).toThrow(new Error('A.java: syntax error'));
  });

  it('fails with the exit status when the engine wrote nothing', () => {
    const root = project();
    const binary = path.join(root, 'nitpicker-engine');
    writeFileSync(binary, '');

    expect(() =>
      produceDesignFacts({
        projectRoot: root,
        modules: SINGLE,
        environment: { NITPICKER_ENGINE: binary },
        engine: { run: () => ({ status: 101, stdout: '', stderr: '' }) },
      }),
    ).toThrow(new Error('exit status 101'));
  });
});

describe('the design findings of a build', () => {
  const environment = { NITPICKER_ENGINE: 'off' };
  const options = { environment, policy: undefined };

  it('takes the preset from the policy of a Gradle run, java without one', () => {
    const root = project();

    for (const policy of [undefined, {}]) {
      const { value } = withEngineNoticesSync(() =>
        gradleDesignFindings({
          projectRoot: root,
          modules: SINGLE,
          options: { ...options, policy },
          reportBase: path.join(root, 'build'),
        }),
      );

      expect(value).toEqual([]);
    }
  });

  it('takes the preset from the policy of a Maven run, java without one', () => {
    const root = project();
    mkdirSync(path.join(root, 'target/nitpicker'), { recursive: true });
    writeFileSync(path.join(root, 'target/nitpicker/manifest.json'), '{}');

    for (const policy of [undefined, {}]) {
      const { value } = withEngineNoticesSync(() =>
        mavenDesignFindings(root, [root], { ...options, policy }),
      );

      expect(value).toEqual([]);
    }
  });
});
