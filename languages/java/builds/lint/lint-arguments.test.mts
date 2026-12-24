import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { zipOf } from '../../../../shared/test-support/archives/zip-writer.mts';
import { lintArguments, isJavaModule } from './lint-arguments.mts';
import { javaPlan } from './test-support/lint-project.mts';
import { temporaryRootMaker, writeFiles } from '../../../../core/test-support/temporary-roots.mts';

const temporary = temporaryRootMaker('nitpicker-lint-arguments-');

describe('isJavaModule', () => {
  it('recognizes explicit, automatic and multi-release modules, in jars and directories', () => {
    const root = temporary();
    const jars = {
      'explicit.jar': { 'module-info.class': '' },
      'automatic.jar': {
        'META-INF/MANIFEST.MF': 'Manifest-Version: 1.0\nAutomatic-Module-Name: demo.auto\n',
      },
      'versioned.jar': { 'META-INF/versions/11/module-info.class': '' },
      'plain.jar': { 'META-INF/MANIFEST.MF': 'Manifest-Version: 1.0\n', 'demo/A.class': '' },
    };
    for (const [name, entries] of Object.entries(jars)) {
      writeFileSync(path.join(root, name), zipOf(entries));
    }
    writeFiles(root, {
      'classes/module-info.class': '',
      'plain-classes/demo/A.class': '',
      'notes.txt': '',
    });

    expect(
      [...Object.keys(jars), 'classes', 'plain-classes', 'notes.txt'].filter((name) =>
        isJavaModule(path.join(root, name)),
      ),
    ).toEqual(['explicit.jar', 'automatic.jar', 'versioned.jar', 'classes']);
  });

  it('treats a jar that is not a zip archive as no module', () => {
    const root = temporary();
    writeFiles(root, { 'broken.jar': 'this is not a zip archive', 'empty.jar': '' });

    expect(['broken.jar', 'empty.jar'].map((name) => isJavaModule(path.join(root, name)))).toEqual([
      false,
      false,
    ]);
  });
});

describe('lintArguments', () => {
  it('runs the Lombok jar the build lists as the only annotation processor', () => {
    const root = temporary();
    writeFiles(root, { 'lombok-1.18.jar': '', 'other.jar': '' });
    const lombok = path.join(root, 'lombok-1.18.jar');
    const plan = javaPlan(root, { classpath: [], processorPath: [lombok] });

    const args = lintArguments(plan, { classes: '/classes', modular: false });

    const at = args.indexOf('-processorpath');
    expect(args.slice(at, at + 2)).toEqual(['-processorpath', lombok]);
    expect(args).not.toContain('-proc:none');
  });
});
