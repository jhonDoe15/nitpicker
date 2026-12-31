import { chmodSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../core/diff/git/test-support/git-repository.mts';
import { measure, pythonEngine, scanFiles } from './python-engine.mts';

const { temporaryRoot } = useGitFixtures();

function project(files: Readonly<Record<string, string>>): string {
  const root = temporaryRoot('nitpicker-python-engine-');
  writeFiles(root, files);
  return root;
}

function printing(report: string): Record<string, string> {
  const binary = path.join(temporaryRoot('nitpicker-fake-engine-'), 'engine');
  const written = `while [ "$1" != "--out" ]; do shift; done\nprintf '%s' '${report}' > "$2"\n`;
  writeFileSync(binary, `#!/bin/sh\n${written}`);
  chmodSync(binary, 0o755);
  return { NITPICKER_ENGINE: binary };
}

describe('the Python engine call', () => {
  it('reads a file in the character set its coding comment names', () => {
    const projectRoot = project({});
    const latin = Buffer.from(
      "# -*- coding: latin-1 -*-\nname = 'é'\n\ndef f():\n    pass\n",
      'latin1',
    );
    writeFileSync(path.join(projectRoot, 'latin.py'), latin);

    expect(pythonEngine({ projectRoot }, ['latin.py']).functions).toHaveLength(1);
  });

  it('asks the engine only for the files it has not measured', () => {
    const context = { projectRoot: project({ 'a.py': 'import os\n', 'b.py': 'import re\n' }) };

    measure(context, ['a.py']);
    writeFileSync(path.join(context.projectRoot, 'a.py'), 'import sys\n');
    const imports = scanFiles(context, ['a.py', 'b.py']);

    expect(Object.values(imports).map((found) => found[0]?.names)).toEqual([['os'], ['re']]);
  });

  it.skipIf(process.platform === 'win32')('rejects a report of another shape', () => {
    const context = { projectRoot: project({ 'a.py': '' }), env: printing('{"schemaVersion":1}') };

    expect(() => pythonEngine(context, ['a.py'])).toThrow(
      new TypeError('The Python engine report is malformed'),
    );
  });

  it.skipIf(process.platform === 'win32')('rejects a report that lacks a part', () => {
    const report = '{"schemaVersion":1,"command":"python","functions":[]}';
    const context = { projectRoot: project({ 'a.py': '' }), env: printing(report) };

    expect(() => pythonEngine(context, ['a.py'])).toThrow(TypeError);
  });

  it('has no imports for a file that does not parse', () => {
    const context = { projectRoot: project({ 'a.py': 'def broken(:\n', 'b.py': 'import re\n' }) };

    expect(Object.keys(scanFiles(context, ['a.py', 'b.py']))).toEqual(['b.py']);
  });
});
