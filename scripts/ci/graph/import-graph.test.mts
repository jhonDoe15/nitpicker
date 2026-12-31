import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import ts from 'typescript';
import { describe, expect, it } from 'vitest';
import {
  CODE_FILE,
  LOADED_GLOB,
  OPAQUE_IMPORT,
  buildGraph,
  dynamicImports,
  importSpecifiers,
  guidePagesRead,
  pathLiterals,
  reExportSpecifiers,
} from './import-graph.mts';

const root = path.resolve(import.meta.dirname, '../../..');
const hermeticGitEnv = { ...process.env, GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1' };
const GIT_TIMEOUT_MS = 60_000;

function graphOf(files: Readonly<Record<string, string>>, seeds?: readonly string[]) {
  return buildGraph(Object.keys(files), seeds ?? Object.keys(files), {
    read: (file) => files[file] ?? '',
  });
}

function codeImportsOf(file: string): string[] {
  return importSpecifiers(readFileSync(path.join(root, file), 'utf8'))
    .map((specifier) => path.posix.join(path.posix.dirname(file), specifier))
    .filter((target) => CODE_FILE.test(target));
}

describe('importSpecifiers', () => {
  it('finds static, dynamic, re-exported and required relative modules, and no others', () => {
    const text = [
      "import a from './a.mts';",
      "import { b } from '../b.mts';",
      "import './effect.mts';",
      "export * from './c.mts';",
      "export { d } from './d.mts';",
      "const e = await import('./e.mts');",
      "const f = require('./f.cjs');",
      'const g = import(`./g.mts`);',
      "import fs from 'node:fs';",
      "import { h } from 'package/h';",
    ].join('\n');

    expect(importSpecifiers(text).toSorted()).toEqual(
      [
        '../b.mts',
        './a.mts',
        './c.mts',
        './d.mts',
        './e.mts',
        './effect.mts',
        './f.cjs',
        './g.mts',
      ].toSorted(),
    );
  });

  it('tells re-exports apart', () => {
    expect(reExportSpecifiers("export * from './c.mts';\nimport x from './x.mts';")).toEqual([
      './c.mts',
    ]);
  });
});

describe('dynamicImports', () => {
  it('reports the literal prefix of a computed specifier and an opaque one', () => {
    expect(dynamicImports(`await import(\`./rules/\${name}.mjs\`);`, 'core/a.mts')).toEqual({
      prefixes: ['./rules/'],
      opaque: false,
      computed: [],
    });
    expect(dynamicImports("await import('./rules/' + name);", 'core/a.mts').prefixes).toEqual([
      './rules/',
    ]);
    expect(dynamicImports('await import(path);', 'core/a.mts')).toEqual({
      prefixes: [],
      opaque: true,
      computed: [{ line: 1, call: 'import(path)' }],
    });
    expect(dynamicImports(`await import(\`\${base}/x.mjs\`);`, 'core/a.mts').opaque).toBe(true);
  });

  it('lists each computed call by line and by its text, whitespace collapsed', () => {
    expect(
      dynamicImports(
        "import('./a.mts');\nawait import(\n  pathToFileURL(file).href,\n);",
        'core/a.mts',
      ).computed,
    ).toEqual([{ line: 2, call: 'import(pathToFileURL(file).href, )' }]);
  });

  it('ignores literal specifiers, packages, regular expressions and Kotlin text', () => {
    const text = `import('./a.mts'); import('pkg'); import(\`pkg/\${x}\`); /import(?:x)/; 'require(x > 0)'`;

    expect(dynamicImports(text, 'core/a.mts')).toEqual({
      prefixes: [],
      opaque: false,
      computed: [],
    });
  });

  it('keeps the prefix of a specifier the text leaves open, and finds none after a bare call', () => {
    expect(dynamicImports("await import('./rules/", 'core/a.mts')).toEqual({
      prefixes: ['./rules/'],
      opaque: false,
      computed: [],
    });
    expect(dynamicImports('await import(', 'core/a.mts')).toEqual({
      prefixes: [],
      opaque: false,
      computed: [],
    });
  });

  it('counts require only where it can be called', () => {
    expect(dynamicImports('require(name);', 'core/a.cjs').opaque).toBe(true);
    expect(dynamicImports('require(name);', 'core/a.mts').opaque).toBe(false);
    expect(
      dynamicImports('const require = createRequire(x); require(name);', 'core/a.mts').opaque,
    ).toBe(true);
  });
});

describe('pathLiterals', () => {
  it('ignores guide links only in the reference page table and keeps separate reads', () => {
    const links = "  guide: 'docs/example.md',\n  guide: 'spec/checks.md',";
    const source = links + "\nread('docs/example.md');";
    expect(pathLiterals('shared/reference/pages.mts', source)).toEqual(['docs/example.md']);
    expect(pathLiterals('reader.mts', links)).toEqual(['docs/example.md', 'spec/checks.md']);
  });

  it('gives a test that imports the guide reader every guide page', () => {
    const reader = "import { guidePages } from '../shared/reference/build/guide-pages.mts';";
    const files = ['docs/java-preset/a.md', 'spec/checks.md', 'README.md', 'core/a.mts'];
    expect(guidePagesRead('core/a.test.mts', reader, files)).toEqual(files.slice(0, 2));
    expect(guidePagesRead('core/a.mts', reader, files)).toEqual([]);
    expect(guidePagesRead('core/a.test.mts', '', files)).toEqual([]);
  });

  it('joins adjacent literal arguments and keeps each literal and each prefix', () => {
    const found = pathLiterals(
      'reader.mts',
      "path.join(import.meta.dirname, 'fixtures', 'sub', 'a.json'); new URL('b.json', import.meta.url);",
    );

    expect(found).toEqual([
      'fixtures',
      'fixtures/sub',
      'fixtures/sub/a.json',
      'sub',
      'sub/a.json',
      'a.json',
      'b.json',
    ]);
  });

  it('skips template literals with substitutions and text that is not a path', () => {
    const found = pathLiterals(
      'reader.mts',
      `f(\`\${dir}/a.json\`, 'two words', '--flag=1', 'x*');`,
    );

    expect(found).toEqual([]);
  });
});

describe('buildGraph', () => {
  it('links imports to the files they name, whether they exist or not', () => {
    const graph = graphOf({
      'core/a.mts': "import { b } from './b.mts';\nimport './gone.mts';",
      'core/b.mts': 'export const b = 1;',
    });

    expect([...(graph.get('core/a.mts') ?? [])].toSorted()).toEqual([
      'core/b.mts',
      'core/gone.mts',
    ]);
  });

  it('links a path literal that names a tracked file from any code file, next to it or from the root', () => {
    const graph = graphOf({
      'core/a.mts': "read(join(import.meta.dirname, 'data', 'x.json')); read('package.json');",
      'core/data/x.json': '{}',
      'package.json': '{}',
    });

    expect([...(graph.get('core/a.mts') ?? [])].toSorted()).toEqual([
      'core/data/x.json',
      'package.json',
    ]);
  });

  it('links a directory literal only from tests and test support, and never the repository root', () => {
    const files = {
      'core/prod.mts': "read('core/data/fixtures');",
      'core/a.test.mts':
        "read(join(import.meta.dirname, 'data/fixtures')); read('.'); read('..'); read('core');",
      'core/test-support/helper.mts': "read('core/data/fixtures');",
      'core/data/fixtures/one.txt': 'x',
    };
    const graph = graphOf(files);

    expect([...(graph.get('core/prod.mts') ?? [])]).toEqual([]);
    expect([...(graph.get('core/a.test.mts') ?? [])]).toEqual(['core/data/fixtures']);
    expect([...(graph.get('core/test-support/helper.mts') ?? [])]).toEqual(['core/data/fixtures']);
  });

  it('scans the code files that the seeds reach, even where the seeds do not list them', () => {
    const graph = graphOf(
      {
        'core/a.mts': "import './fixtures/b.mts';",
        'core/fixtures/b.mts': "import '../c.mts';",
        'core/c.mts': '',
      },
      ['core/a.mts'],
    );

    expect([...graph.keys()].toSorted()).toEqual([
      'core/a.mts',
      'core/c.mts',
      'core/fixtures/b.mts',
    ]);
  });
});

describe('buildGraph with computed imports', () => {
  it('links the tree a literal prefix names, and marks a prefix-less import as opaque', () => {
    const graph = graphOf({
      'core/a.mts': `await import(\`./rules/\${name}.mjs\`);`,
      'core/b.mts': 'await import(path);',
    });

    expect([...(graph.get('core/a.mts') ?? [])]).toEqual(['core/rules']);
    expect([...(graph.get('core/b.mts') ?? [])]).toEqual([OPAQUE_IMPORT]);
  });

  it('links the folder of a prefix that ends inside a file name', () => {
    const graph = graphOf({ 'core/a.mts': `await import(\`./rules/rule-\${name}.mjs\`);` });

    expect([...(graph.get('core/a.mts') ?? [])]).toEqual(['core/rules']);
  });

  it('links only the glob node of a repository loader whose review lists no loads', () => {
    const graph = buildGraph(['core/a.mts', 'core/b.mts'], ['core/a.mts'], {
      read: () => 'await import(registry(name));',
      reviews: [
        { file: 'core/a.mts', kind: 'repo-files', calls: ['import(registry(name))'], reason: 'r' },
      ],
    });

    expect([...(graph.get('core/a.mts') ?? [])]).toEqual([LOADED_GLOB]);
  });

  it('follows the review of a computed call: no edge, edges to its globs, or opaque', () => {
    const files: Readonly<Record<string, string>> = {
      'core/a.mts':
        'await import(configPath);\nawait import(registry(name));\nawait import(other);',
      'core/presets/one.mts': '',
      'core/presets/two.json': '{}',
    };
    const graph = buildGraph(Object.keys(files), ['core/a.mts'], {
      read: (file) => files[file] ?? '',
      reviews: [
        { file: 'core/a.mts', kind: 'project-files', calls: ['import(configPath)'], reason: 'r' },
        {
          file: 'core/a.mts',
          kind: 'repo-files',
          calls: ['import(registry(name))'],
          loads: ['core/presets/*.mts'],
          reason: 'r',
        },
      ],
    });

    expect([...(graph.get('core/a.mts') ?? [])].toSorted()).toEqual(
      [OPAQUE_IMPORT, `${LOADED_GLOB}core/presets/*.mts`, 'core/presets/one.mts'].toSorted(),
    );
  });
});

describe('the scanner on this repository', () => {
  const tracked = execFileSync('git', ['ls-files', '--cached', '--others', '--exclude-standard'], {
    cwd: root,
    env: hermeticGitEnv,
    timeout: GIT_TIMEOUT_MS,
    encoding: 'utf8',
    maxBuffer: 1 << 28,
  })
    .split('\n')
    .filter((file) => CODE_FILE.test(file));

  it('finds every relative import that the TypeScript compiler finds, in every code file', () => {
    const missing = tracked.flatMap((file) => {
      const text = readFileSync(path.join(root, file), 'utf8');
      const found = new Set(importSpecifiers(text));
      return ts
        .preProcessFile(text, true, true)
        .importedFiles.map(({ fileName }) => fileName)
        .filter((specifier) => /^\.{1,2}\//u.test(specifier) && !found.has(specifier))
        .map((specifier) => `${file} imports ${specifier}`);
    });

    expect(missing).toEqual([]);
  });

  it('keeps the modules that CI runs before npm ci free of packages', () => {
    const modules = new Set<string>();
    const pending = ['scripts/ci/affected-tests.mts', 'scripts/ci/affected-jobs.mts'];
    for (const file of pending) {
      if (modules.has(file)) {
        continue;
      }
      modules.add(file);
      for (const target of codeImportsOf(file)) {
        pending.push(target);
      }
    }
    const packages = [...modules].flatMap((file) =>
      [
        ...readFileSync(path.join(root, file), 'utf8').matchAll(
          /^import\s+(?!type\b)[^'"]*from\s+['"]([^'"]+)['"]/gmu,
        ),
      ]
        .map((match) => match[1] ?? '')
        .filter((specifier) => !(specifier.startsWith('.') || specifier.startsWith('node:')))
        .map((specifier) => `${file} imports ${specifier}`),
    );

    expect(modules.size).toBeGreaterThan(5);
    expect(packages).toEqual([]);
  });
});
