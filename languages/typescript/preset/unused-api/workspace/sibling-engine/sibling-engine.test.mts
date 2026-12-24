import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import { codeFilesUnder } from '../../program.mts';
import { relevantSiblingFiles } from '../sibling-imports.mts';
import { type EngineSiblingRequest, engineSiblingFiles } from './sibling-engine.mts';

function echoEngineText(seen: string, answer: string, status: number): string {
  return `#!/usr/bin/env node
const { copyFileSync, readFileSync, writeFileSync } = require('node:fs');
const args = process.argv.slice(2);
const request = args[args.indexOf('--request') + 1];
const out = args[args.indexOf('--out') + 1];
copyFileSync(request, ${JSON.stringify(seen)});
writeFileSync(out, readFileSync(${JSON.stringify(answer)}, 'utf8'));
process.exit(${String(status)});
`;
}

const hasEngine = findEngine(process.env) !== undefined;
const NO_VALUE: unknown = JSON.parse('null');
const GLOBS = ['dist/**', '**/node_modules/**'];

let root: string;

function written(relative: string, text: string): string {
  const file = path.join(root, relative);
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, text);
  return file;
}

function packages(): { dir: string; name: string; manifest: unknown }[] {
  return ['app', 'ui', 'core', 'lib'].map((name) => ({
    dir: path.join(root, name),
    name: name === 'app' ? 'app' : `@w/${name}`,
    manifest: {},
  }));
}

function optionsWithBaseUrl(): EngineSiblingRequest['options'] {
  const options: EngineSiblingRequest['options'] = {
    paths: { '~app/*': ['app/src/*'] },
    pathsBasePath: root,
  };
  Reflect.set(options, 'baseUrl', root);
  return options;
}

function request(environment: Record<string, string>): EngineSiblingRequest {
  const all = packages();
  return {
    projectRoot: path.join(root, 'app'),
    roots: all.slice(1).map(({ dir }) => dir),
    packages: all,
    excludedGlobs: GLOBS,
    options: optionsWithBaseUrl(),
    environment,
  };
}

function echoEngine(answer: unknown, status = 0): Record<string, string> {
  const answerFile = written('answer.json', JSON.stringify(answer));
  const engine = written('bin/engine', echoEngineText(seenFile(), answerFile, status));
  chmodSync(engine, 0o755);
  return { NITPICKER_ENGINE: engine, NITPICKER_IMPORT_SCANS: path.join(root, 'scans') };
}

function seenFile(): string {
  return path.join(root, 'seen.json');
}

beforeEach(() => {
  root = mkdtempSync(path.join(tmpdir(), 'sibling-engine-'));
});

afterEach(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('engineSiblingFiles', () => {
  it('sends the package, its siblings, the aliases and the scans folder, and returns the files', () => {
    expect(engineSiblingFiles(request(echoEngine({ files: ['/x/a.ts'] })))).toEqual(['/x/a.ts']);
    expect(JSON.parse(readFileSync(seenFile(), 'utf8'))).toEqual({
      projectRoot: path.join(root, 'app'),
      roots: ['ui', 'core', 'lib'].map((name) => path.join(root, name)),
      packages: packages().map(({ dir, name }) => ({ dir, name })),
      excludedGlobs: GLOBS,
      aliases: [['~app/*', [path.join(root, 'app/src/*')]]],
      baseUrl: root,
      scans: path.join(root, 'scans'),
    });
  });

  it('leaves the pick to Node when the engine hands it back, is off or fails', () => {
    expect(
      engineSiblingFiles(request(echoEngine({ handBack: 'nested repository' }))),
    ).toBeUndefined();
    expect(
      engineSiblingFiles(
        request({ ...echoEngine({ files: [] }), NITPICKER_STRUCTURE_ENGINE: 'off' }),
      ),
    ).toBeUndefined();
    expect(engineSiblingFiles(request(echoEngine({ files: [] }, 1)))).toBeUndefined();
  });

  it('leaves the pick to Node when the engine writes no answer, and asks nothing without siblings', () => {
    const environment = echoEngine({ files: ['/x/a.ts'] });
    rmSync(path.join(root, 'answer.json'));
    expect(engineSiblingFiles(request(environment))).toBeUndefined();
    expect(engineSiblingFiles({ ...request(environment), roots: [] })).toEqual([]);
  });

  it('sends no base URL and no scans folder when there are none, and refuses files that are not text', () => {
    const environment = echoEngine({ files: ['/x/a.ts'] });
    const withoutScans = { NITPICKER_ENGINE: environment['NITPICKER_ENGINE'] ?? '' };
    const options = { paths: { '~app/*': ['app/src/*'] }, pathsBasePath: root };

    expect(engineSiblingFiles({ ...request(withoutScans), options })).toEqual(['/x/a.ts']);
    expect(JSON.parse(readFileSync(seenFile(), 'utf8'))).toEqual({
      projectRoot: path.join(root, 'app'),
      roots: ['ui', 'core', 'lib'].map((name) => path.join(root, name)),
      packages: packages().map(({ dir, name }) => ({ dir, name })),
      excludedGlobs: GLOBS,
      aliases: [['~app/*', [path.join(root, 'app/src/*')]]],
      baseUrl: NO_VALUE,
      scans: NO_VALUE,
    });
    expect(engineSiblingFiles(request(echoEngine({ files: ['/x/a.ts', 5] })))).toBeUndefined();
  });

  it('leaves the pick to Node when there is no engine binary, unless the run requires one', () => {
    const missing = { NITPICKER_ENGINE: path.join(root, 'bin', 'no-engine') };

    expect(engineSiblingFiles(request(missing))).toBeUndefined();
    expect(() =>
      engineSiblingFiles(request({ ...missing, NITPICKER_STRUCTURE_ENGINE: 'required' })),
    ).toThrow(/there is no engine binary/u);
  });

  it('fails a run that requires the engine when the engine fails', () => {
    const environment = { ...echoEngine({ files: [] }, 1), NITPICKER_STRUCTURE_ENGINE: 'required' };
    expect(() => engineSiblingFiles(request(environment))).toThrow(/required/u);
  });
});

describe.runIf(hasEngine)('sibling files from the engine', () => {
  it('picks the same files as Node', () => {
    written('ui/src/a.ts', "export * from 'app/thing';");
    written('ui/src/z.ts', "import 'ui/n';");
    written('core/index.ts', "export * from '~app/deep';");
    written('ui/src/b.tsx', "import { c } from '@w/core';");
    written('lib/x.ts', "import '../app/src/q';");
    written('lib/y.mjs', "import 'app2';");
    written('lib/dist/out.ts', "import 'app';");
    written('lib/types.d.ts', "import 'app';");
    written('lib/.hidden/h.ts', "import 'app';");
    written('lib/node_modules/m/i.js', "require('app');");
    written('lib/package.json', '{"name":"@w/lib"}');
    written('lib/reports/quality/copy.ts', "import 'app';");
    const shown = written('lib/src/reports/quality/shown.ts', "import 'app';");
    const given = request({ NITPICKER_IMPORT_SCANS: path.join(root, 'scans') });
    const { projectRoot, roots, packages: all, options, environment } = given;
    const files = codeFilesUnder(roots, { excludedGlobs: GLOBS }, projectRoot);
    const expected = relevantSiblingFiles({
      projectRoot,
      files,
      packages: all,
      options,
      environment,
    });
    expect(expected.length).toBeGreaterThan(3);
    expect(expected.filter((file) => file.includes('reports'))).toEqual([shown]);
    expect(
      engineSiblingFiles({ ...given, environment: { ...process.env, ...environment } }),
    ).toEqual(expected);
  });
});
