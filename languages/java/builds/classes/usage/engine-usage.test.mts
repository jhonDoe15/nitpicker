import { mkdirSync, readFileSync, symlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { writeJar } from '../../../adapters/spring/unbound-keys/test-support/metadata-jar.mts';
import { temporaryTrees } from '../../../test-support/temporary-trees.mts';
import { referencedNames, usesArchive } from '../class-references.mts';
import { classWithStrings, descriptorOfLength } from '../test-support/class-bytes.mts';
import { usageFromEngine } from './engine-usage.mts';

const trees = temporaryTrees('nitpicker-class-usage-test-');
afterEach(trees.cleanup);

const engine = findEngine(process.env);
const NAMED = descriptorOfLength(69, 'org/acme/widgets');

function project(): { report: string; classes: string; archives: string[] } {
  const root = trees.tree();
  const write = (file: string, bytes: string | Uint8Array): void => {
    mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    writeFileSync(path.join(root, file), bytes);
  };
  write('classes/demo/A.class', classWithStrings([NAMED, 'not/a/descriptor']));
  write('classes/demo/Text.class', 'xLorg/raw/Name; no class file');
  write(`named/${NAMED.slice(1, -1)}.class`, '');
  write('raw/org/raw/Name.class', '');
  write('service/META-INF/services/javax.annotation.processing.Processor', '');
  write('processor/Generated.class', '');
  write('unused/org/other/Thing.class', '');
  write('broken.jar', 'no zip');
  writeJar(path.join(root, 'used.jar'), { [`${NAMED.slice(1, -1)}.class`]: '' });
  writeJar(path.join(root, 'other.jar'), { 'org/other/Thing.class': '' });
  const names = [
    'named',
    'raw',
    'service',
    'processor',
    'unused',
    'broken.jar',
    'used.jar',
    'other.jar',
  ];
  const archives = names.map((name) => path.join(root, name));
  const classes = path.join(root, 'classes');
  const report = path.join(root, 'dependencies.json');
  const declared = archives.map((archive) => ({ archivePaths: [archive] }));
  write('dependencies.json', JSON.stringify({ classDirectories: [classes], declared }));
  return { report, classes, archives };
}

describe('usageFromEngine', () => {
  it.skipIf(engine === undefined)('decides usage as Node does', () => {
    const { report, classes, archives } = project();
    const names = referencedNames([classes]);

    expect(usageFromEngine([report]).get(report)).toEqual(
      archives.map((archive) => usesArchive(archive, names)),
    );
  });

  it.skipIf(engine === undefined)(
    'leaves a report with a linked folder or a missing archive to Node',
    () => {
      const { report, classes, archives } = project();
      symlinkSync(
        path.join(path.dirname(report), 'named'),
        path.join(classes, 'linked'),
        'junction',
      );

      expect(usageFromEngine([report])).toEqual(new Map());

      const missing = path.join(path.dirname(report), 'missing.json');
      const declared = [{ archivePaths: [path.join(classes, 'gone.jar'), archives[0]] }];
      writeFileSync(missing, JSON.stringify({ classDirectories: [], declared }));

      expect(usageFromEngine([missing])).toEqual(new Map());
    },
  );

  it('knows nothing without an engine', () => {
    const { report } = project();

    expect(usageFromEngine([report], { environment: { NITPICKER_ENGINE: 'off' } })).toEqual(
      new Map(),
    );
  });

  it.skipIf(engine === undefined)('says so when the engine fails', () => {
    const lines: string[] = [];
    const { report } = project();

    const usage = usageFromEngine([report], {
      run: () => ({ status: 1, stdout: '', stderr: 'boom' }),
      log: { write: (line: string) => (lines.push(line), true) },
    });

    expect(usage).toEqual(new Map());
    expect(lines).toEqual([
      'nitpicker: the engine did not read the class usage, Node does: boom\n',
    ]);
  });

  it.skipIf(engine === undefined)('names the exit status of a silent failure', () => {
    const lines: string[] = [];
    const { report } = project();

    usageFromEngine([report], {
      run: () => ({ status: 2, stdout: '', stderr: '' }),
      log: { write: (line: string) => (lines.push(line), true) },
    });

    expect(lines).toEqual([
      'nitpicker: the engine did not read the class usage, Node does: exit status 2\n',
    ]);
  });

  it.skipIf(engine === undefined)('takes only the lists from the answer', () => {
    const { report } = project();

    const usage = usageFromEngine([report], {
      run: (args) => {
        const list = readFileSync(String(args[2]), 'utf8').trim();
        writeFileSync(String(args[4]), JSON.stringify({ [list]: [true, 1], other: 'no list' }));
        return { status: 0, stdout: '', stderr: '' };
      },
    });

    expect([...usage]).toEqual([[report, [true, false]]]);
  });
});
