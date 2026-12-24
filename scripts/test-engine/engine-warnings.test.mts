import { existsSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../shared/test-support/temp-projects.mts';
import { engineWarnings } from './engine-warnings.mts';

const PACKAGED = 'engine/bin/linux-x64/nitpicker-engine';
const RELEASE = 'engine/target/release/nitpicker-engine';
const DEBUG = 'engine/target/debug/nitpicker-engine';
const RULE = 'engine/src/java/rule.rs';
const BUILD = '(cd engine && CARGO_PROFILE_RELEASE_LTO=false cargo build --release)';
const MISSING =
  'No engine binary in engine/bin/linux-x64/nitpicker-engine or engine/target/release/nitpicker-engine. ' +
  'Tests that pass their own environment look only there, not at NITPICKER_ENGINE or a debug build, ' +
  `so the engine checks they test find nothing. Run: ${BUILD}`;

const project = useTempProjects('engine-warnings-');

function repository(modified: Readonly<Record<string, number>>) {
  const root = project(Object.fromEntries(Object.keys(modified).map((file) => [file, ''])));
  for (const [file, time] of Object.entries(modified)) {
    utimesSync(path.join(root, file), time, time);
  }
  return {
    file: (name: string) => path.join(root, name),
    listInputs: (binary: string, inputs: readonly string[]) => {
      const files = inputs.map((name) => path.join(root, name).replaceAll(' ', '\\ '));
      writeFileSync(
        path.join(root, `${binary}.d`),
        `${path.join(root, binary)}: ${files.join(' ')}\n`,
      );
    },
    warnings: (environment: Readonly<Record<string, string>> = {}) =>
      engineWarnings(environment, { platform: 'linux', arch: 'x64', root, exists: existsSync }),
  };
}

function older(binary: string, input: string): string {
  return `The engine binary ${binary} is older than ${input}, so engine tests can fail on code that is right. Build it again, for a release build with: ${BUILD}`;
}

describe('engine warnings of a test run', () => {
  it('says nothing about a release build newer than its inputs', () => {
    const { listInputs, warnings } = repository({ [RULE]: 200, [RELEASE]: 300 });
    listInputs(RELEASE, [RULE]);

    expect(warnings()).toEqual([]);
    expect(warnings({ NITPICKER_ENGINE: 'off' })).toEqual([]);
  });

  it('says where the tests look when only a debug build exists', () => {
    const { file, warnings } = repository({ [RULE]: 200, [DEBUG]: 300 });

    expect(warnings({ NITPICKER_ENGINE: file(DEBUG) })).toEqual([MISSING]);
    expect(warnings()).toEqual([MISSING]);
  });

  it('names the release and the chosen build that are older than one of their inputs', () => {
    const table = 'engine/src/java/class names.txt';
    const { file, listInputs, warnings } = repository({
      [RULE]: 100,
      [table]: 200,
      [RELEASE]: 150,
      [DEBUG]: 150,
    });
    listInputs(RELEASE, [RULE, table]);
    listInputs(DEBUG, [RULE, table]);

    expect(warnings({ NITPICKER_ENGINE: file(DEBUG) })).toEqual([
      older(file(RELEASE), file(table)),
      older(file(DEBUG), file(table)),
    ]);
  });

  it('says nothing about sources the build does not read, deleted inputs and a build with no list', () => {
    const { listInputs, warnings } = repository({ [RULE]: 200, [RELEASE]: 150 });
    expect(warnings()).toEqual([]);

    listInputs(RELEASE, ['engine/src/deleted.rs']);
    expect(warnings()).toEqual([]);
  });

  it('tells to delete a packaged copy that hides a newer release build', () => {
    const { file, warnings } = repository({ [PACKAGED]: 150, [RELEASE]: 300 });

    expect(warnings()).toEqual([
      `The engine binary ${file(PACKAGED)} is used before the newer ${file(RELEASE)}. Delete it.`,
    ]);
  });
});
