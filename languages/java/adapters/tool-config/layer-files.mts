import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { GRADLE_DIRECTORY } from '../../builds/java-build.mts';
import { layerPmdRulesets } from './pmd-layers.mts';
import type { LayerFilesOptions, PmdLayerFiles } from './pmd-types.mts';

export const NITPICKER_RULESET = path.join(GRADLE_DIRECTORY, 'pmd-ruleset.xml');
export const TEST_RULESET = path.join(GRADLE_DIRECTORY, 'pmd-test-ruleset.xml');
export const MAIN_RULESET = path.join(GRADLE_DIRECTORY, 'pmd-main-ruleset.xml');

const NO_LAYERS: PmdLayerFiles = {
  nitpicker: undefined,
  project: undefined,
  tests: undefined,
  main: undefined,
  overlaid: [],
};

export function pmdLayerFiles({
  project,
  projectWins,
  assertionHelpers = [],
  directory,
}: LayerFilesOptions): PmdLayerFiles {
  if (project === undefined && assertionHelpers.length === 0) {
    return { ...NO_LAYERS };
  }
  const layers = layerPmdRulesets({
    nitpickerPath: NITPICKER_RULESET,
    nitpickerText: readFileSync(NITPICKER_RULESET, 'utf8'),
    testText: readFileSync(TEST_RULESET, 'utf8'),
    mainPath: MAIN_RULESET,
    mainText: readFileSync(MAIN_RULESET, 'utf8'),
    projectText: project === undefined ? undefined : readFileSync(project, 'utf8'),
    projectWins,
    assertionHelpers,
  });
  mkdirSync(directory, { recursive: true });
  const nitpickerFile = path.join(directory, 'pmd-nitpicker.xml');
  writeFileSync(nitpickerFile, layers.nitpicker);
  if (layers.project === undefined) {
    return { ...NO_LAYERS, nitpicker: nitpickerFile };
  }
  const projectFile = path.join(directory, 'pmd-project.xml');
  writeFileSync(projectFile, layers.project);
  const testsFile = path.join(directory, 'pmd-test-rules.xml');
  writeFileSync(testsFile, layers.tests ?? '');
  const mainFile = path.join(directory, 'pmd-main-rules.xml');
  writeFileSync(mainFile, layers.main ?? '');
  return {
    nitpicker: nitpickerFile,
    project: projectFile,
    tests: testsFile,
    main: mainFile,
    overlaid: layers.overlaid,
  };
}
