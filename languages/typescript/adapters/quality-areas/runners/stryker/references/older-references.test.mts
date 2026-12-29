import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { writeFiles } from '../../../../../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../../../../../core/diff/git/test-support/git-repository.mts';
import { temporaryProjectMaker } from '../../../../../../../core/test-support/temporary-roots.mts';
import { PACKAGE_ROOT } from '../../../../../../../core/tooling/tool-resolution.mts';
import { HEAD_POLICY_ENV } from '../../../../../../../shared/head-policy.mts';
import { fieldOf, listOf, parseJson, textOf } from '../../../../../../../shared/values/readers.mts';
import { typescriptApi } from '../../../../typed/typescript-program.mts';
import { parseArguments } from '../../../arguments.mts';
import { openMutationChecker } from '../../../../mutation-checker/survivors/check-survivors.mts';
import { createdFilesTracker, writeStrykerTsconfig } from '../stryker-config.mts';
import { olderReferences } from './older-references.mts';

const { temporaryRoot } = useGitFixtures();
const writtenProject = temporaryProjectMaker('nitpicker-older-references-');

const LIGHT = { lib: ['es5'], types: [], skipLibCheck: true };
const LIBRARY = { ...LIGHT, composite: true, outDir: 'out', rootDir: '.' };

function project(configs: Readonly<Record<string, unknown>>) {
  const root = writtenProject(
    Object.fromEntries(
      Object.entries(configs).flatMap(([folder, config]) => [
        [`${folder}/tsconfig.json`, JSON.stringify(config)],
        [`${folder}/a.ts`, 'export const a = 1;\n'],
      ]),
    ),
  );
  const copies: string[] = [];
  const rewritten = olderReferences((file, text) => {
    copies.push(path.relative(root, path.dirname(file)));
    writeFileSync(file, text, { flag: 'wx' });
  });
  const configPath = path.join(root, 'run.json');
  return {
    copies,
    configPath,
    rewrite: (config: object) => rewritten(JSON.stringify(config), configPath),
  };
}

function referencesOf(file: string, text: string): string[] {
  return listOf(fieldOf(parseJson(text), 'references')).map((reference) =>
    path.resolve(path.dirname(file), textOf(fieldOf(reference, 'path'))),
  );
}

function buildErrors(configPath: string): string[] {
  const ts = typescriptApi();
  const errors: string[] = [];
  const host = ts.createSolutionBuilderHost(
    { ...ts.sys, writeFile: () => undefined, createDirectory: () => undefined },
    undefined,
    (diagnostic) => {
      errors.push(ts.flattenDiagnosticMessageText(diagnostic.messageText, '\n'));
    },
  );
  ts.createSolutionBuilder(host, [configPath], {}).build();
  return errors;
}

describe('the references of a config TypeScript 6 reads', () => {
  it('point at copies without options only TypeScript 7 knows, wherever they are in the graph', () => {
    const { copies, configPath, rewrite } = project({
      app: { compilerOptions: LIBRARY, references: [{ path: '../shared' }] },
      plain: { compilerOptions: LIBRARY },
      shared: { compilerOptions: { ...LIBRARY, checkers: 4 } },
    });
    const config = {
      files: [],
      references: [
        { path: 'app' },
        { path: 'plain/tsconfig.json' },
        { path: 'shared', circular: false },
      ],
    };
    writeFileSync(configPath, JSON.stringify(config));
    const refused = "Unknown compiler option 'checkers'. Did you mean 'checkJs'?";
    expect(new Set(buildErrors(configPath))).toEqual(new Set([refused]));

    const text = rewrite(config);
    writeFileSync(configPath, text);

    expect(copies).toEqual(['app', 'shared']);
    expect(buildErrors(configPath)).toEqual([]);
    const [app = '', plain, shared = ''] = referencesOf(configPath, text);
    expect(plain).toBe(path.join(path.dirname(configPath), 'plain/tsconfig.json'));
    expect(referencesOf(app, readFileSync(app, 'utf8'))).toEqual([shared]);
    expect(fieldOf(listOf(fieldOf(parseJson(text), 'references'))[2], 'circular')).toBe(false);
  });

  it('get one copy each when the text is written a second time', () => {
    const { copies, rewrite } = project({ lib: { compilerOptions: { checkers: 4 } } });
    const config = { references: [{ path: './lib' }] };

    expect(rewrite(config)).toBe(rewrite(config));
    expect(copies).toEqual(['lib']);
  });

  it('stay as written when TypeScript 6 accepts them, when they form a cycle or are missing', () => {
    const { copies, rewrite } = project({
      one: { compilerOptions: LIBRARY, references: [{ path: '../two' }] },
      two: { compilerOptions: LIBRARY, references: [{ path: '../one' }] },
    });
    const config = { references: [{ path: './one' }, { path: './missing' }] };

    expect(rewrite(config)).toBe(JSON.stringify(config));
    expect(copies).toEqual([]);
  });
});

describe('the mutation config of a project that selects a config with references', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it.each([
    { written: 'once', text: 'export const a = 1;\n' },
    {
      written: 'again for relaxed options',
      text: 'export const a = 1;\nexport const b: string = a;\n',
    },
  ])(
    'uses copies TypeScript 6 accepts, tracked for removal, written $written',
    async ({ text }) => {
      const root = path.join(temporaryRoot('nitpicker-diff-'), 'head');
      writeFiles(root, {
        'package.json': '{"name":"p","type":"module"}',
        'policy.json': '{"tools":{"typescript":{"project":"tsconfig.json"}}}',
        'tsconfig.json': JSON.stringify({
          compilerOptions: { ...LIGHT, lib: ['es5'], types: [] },
          files: ['main.ts'],
          references: [{ path: './sub' }],
        }),
        'main.ts': text,
        'sub/tsconfig.json': JSON.stringify({
          compilerOptions: { ...LIBRARY, lib: ['es5'], types: [], checkers: 4 },
        }),
        'sub/a.ts': 'export const a = 1;\n',
      });
      vi.stubEnv(HEAD_POLICY_ENV, path.join(root, 'policy.json'));
      const roots = ['--project-root', root, '--policy-root', PACKAGE_ROOT];
      const run = ['--analyzer-name', 'mutation', '--kind', 'mutation', '--snapshot', 'head'];
      const createdFiles = createdFilesTracker();

      const options = parseArguments([...run, ...roots, '--tool-root', PACKAGE_ROOT], process.env);
      const tsconfig = writeStrykerTsconfig(options, {
        sourceRelativePath: 'tsconfig.stryker.json',
        createdFiles,
      });
      const prepared = await openMutationChecker({ options, tsconfig, engine: 'project' });
      await prepared.checker.close();
      const { tsconfigPath } = prepared;

      const references = referencesOf(tsconfigPath, readFileSync(tsconfigPath, 'utf8'));
      expect(references).not.toEqual([path.join(root, 'sub')]);
      expect(createdFiles.paths()).toEqual([...references, tsconfigPath]);
      expect(buildErrors(tsconfigPath).join()).not.toContain('checkers');
    },
  );
});
