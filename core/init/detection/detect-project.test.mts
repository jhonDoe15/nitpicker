import { describe, expect, it } from 'vitest';
import type { FileMap } from '../../diff/git/test-support/fixture-files.mts';
import { useProjects } from '../test-support/projects.mts';
import { detectProject, detectProjectAs } from './detect-project.mts';
import { loadAllLanguages, DEFAULT_PRESET } from '../../languages/language-table.mts';

await loadAllLanguages();

const project = useProjects();
const SOURCE = 'export const value = 1;\n';
const TYPED_SOURCE = 'export const value: number = 1;\n';
const MAVEN_KOTLIN_NOTE =
  'This Maven project has Kotlin sources, but the kotlin preset needs a Gradle build today, so the java preset is set. It checks the Java sources only.';
const NO_SOURCES_NOTE =
  'No TypeScript or JavaScript sources under src yet, so the TypeScript preset is set. For another layout, set "layout.sourceRoots" in nitpicker.config.json.';

function detected(files: FileMap) {
  const { preset, family, summary, notes } = detectProject(project(files));
  return { preset, family, summary, notes };
}

function node(preset: string, summary: string, notes: readonly string[] = []) {
  return { preset, family: 'node', summary, notes };
}

function python(summary: string) {
  return { preset: 'python', family: 'python', summary, notes: [] };
}

function jvm(preset: string, summary: string, notes: readonly string[] = []) {
  return { preset, family: 'jvm', summary, notes };
}

describe('TypeScript and JavaScript detection', () => {
  it('picks TypeScript for TypeScript sources', () => {
    expect(detected({ 'package.json': '{}', 'src/index.ts': TYPED_SOURCE })).toEqual(
      node(DEFAULT_PRESET, 'TypeScript, npm, Vitest'),
    );
  });

  it('picks JavaScript for JavaScript sources without TypeScript or a tsconfig', () => {
    const expected = node('javascript', 'JavaScript, npm, Vitest');

    expect(detected({ 'package.json': '{}', 'src/index.js': SOURCE })).toEqual(expected);
    expect(detected({ 'package.json': '{}', 'src/index.mjs': SOURCE })).toEqual(expected);
  });

  it('picks JavaScript for a project that has no package.json yet', () => {
    expect(detected({ 'src/index.js': SOURCE })).toEqual(
      node('javascript', 'JavaScript, npm, Vitest'),
    );
  });

  it('keeps TypeScript when a tsconfig.json exists', () => {
    const files = { 'package.json': '{}', 'tsconfig.json': '{}', 'src/index.js': SOURCE };

    expect(detected(files)).toEqual(node(DEFAULT_PRESET, 'TypeScript, npm, Vitest'));
  });

  it('keeps TypeScript when one TypeScript file sits among JavaScript ones', () => {
    const files = { 'package.json': '{}', 'src/a.js': SOURCE, 'src/b.mts': TYPED_SOURCE };

    expect(detected(files)).toEqual(node(DEFAULT_PRESET, 'TypeScript, npm, Vitest'));
  });

  it('keeps TypeScript for JSX sources, which only that preset reads', () => {
    expect(detected({ 'package.json': '{}', 'src/App.jsx': SOURCE })).toEqual(
      node(DEFAULT_PRESET, 'TypeScript, npm, Vitest'),
    );
  });

  it('names React in a TypeScript project that depends on it', () => {
    const files = {
      'package.json': '{"dependencies":{"react":"19.0.0"}}',
      'src/App.tsx': TYPED_SOURCE,
    };

    expect(detected(files)).toEqual(node(DEFAULT_PRESET, 'TypeScript with React, npm, Vitest'));
  });

  it('never calls a JavaScript project a React project', () => {
    const files = { 'package.json': '{"dependencies":{"react":"19.0.0"}}', 'src/a.js': SOURCE };

    expect(detected(files)).toEqual(node('javascript', 'JavaScript, npm, Vitest'));
  });

  it('follows the package manager and the test runner the project uses', () => {
    const files = {
      'package.json': '{"scripts":{"test":"jest"}}',
      'pnpm-lock.yaml': '',
      'src/index.ts': TYPED_SOURCE,
    };

    expect(detected(files)).toEqual(node(DEFAULT_PRESET, 'TypeScript, pnpm, Jest'));
  });

  it.each([
    ['mocha', 'Mocha'],
    ['jest', 'Jest'],
    ['node --test', 'node:test'],
  ])('follows the %s runner of a JavaScript project too', (test, runner) => {
    const files = { 'package.json': JSON.stringify({ scripts: { test } }), 'src/index.js': SOURCE };

    expect(detected(files)).toEqual(node('javascript', `JavaScript, npm, ${runner}`));
  });

  it('looks for sources in the source roots of an existing config', () => {
    const files = {
      'package.json': '{}',
      'nitpicker.config.json': '{ "layout": { "sourceRoots": ["lib"] } }',
      'lib/index.js': SOURCE,
    };

    expect(detected(files)).toEqual(node('javascript', 'JavaScript, npm, Vitest'));
  });

  it('names the configured source roots when they hold no sources', () => {
    const files = {
      'package.json': '{}',
      'nitpicker.config.json': '{ "layout": { "sourceRoots": ["lib", "app"] } }',
    };

    expect(detected(files).notes).toEqual([
      'No TypeScript or JavaScript sources under lib, app yet, so the TypeScript preset is set. For another layout, set "layout.sourceRoots" in nitpicker.config.json.',
    ]);
  });

  it('proposes the roots instead of saying "yet" when the sources sit outside src', () => {
    const files = { 'package.json': '{}', 'packages/a/src/index.ts': TYPED_SOURCE };

    expect(detected(files).notes).toEqual([
      'No TypeScript or JavaScript files under src; nothing was analyzed. Set "layout.sourceRoots" ' +
        '(this repository has TypeScript files under packages/a/src).',
    ]);
  });

  it('sets the source roots to the folders that hold the code when there is no config yet', () => {
    const root = project({
      'package.json': '{}',
      'index.tsx': TYPED_SOURCE,
      'components/App.tsx': TYPED_SOURCE,
      'test/app.test.ts': TYPED_SOURCE,
      'scripts/build.mjs': SOURCE,
    });

    const { preset, notes, settings } = detectProject(root);

    expect({ preset, notes, settings }).toEqual({
      preset: DEFAULT_PRESET,
      notes: [
        'Its code is under components, not src, so init sets "layout.sourceRoots" to ["components"]. ' +
          'The code at the folder top (1 file) stays out of the checks.',
      ],
      settings: { layout: { sourceRoots: ['components'] } },
    });
  });

  it('counts the files left at the folder top', () => {
    const root = project({
      'package.json': '{}',
      'a.ts': TYPED_SOURCE,
      'b.ts': TYPED_SOURCE,
      'components/App.tsx': TYPED_SOURCE,
    });

    expect(detectProject(root).notes).toEqual([
      'Its code is under components, not src, so init sets "layout.sourceRoots" to ["components"]. ' +
        'The code at the folder top (2 files) stays out of the checks.',
    ]);
  });

  it('sets the project root for TypeScript files that sit only at the folder top', () => {
    const root = project({
      'package.json': '{}',
      'auth.ts': TYPED_SOURCE,
      'body.ts': TYPED_SOURCE,
    });

    const { preset, notes, settings } = detectProject(root);

    expect({ preset, notes, settings }).toEqual({
      preset: DEFAULT_PRESET,
      notes: [
        'Its code is at the project root, so init sets "layout.sourceRoots" to ["."]. ' +
          'node_modules, tests, build output and tool config files stay out of the checks.',
      ],
      settings: { layout: { sourceRoots: ['.'] } },
    });
  });

  it('sets the project root for a TypeScript package whose main points into dist', () => {
    const root = project({
      'package.json': JSON.stringify({ main: 'dist/index.js' }),
      'tsconfig.json': '{}',
      'index.ts': TYPED_SOURCE,
      'util.ts': TYPED_SOURCE,
    });

    const { preset, settings } = detectProject(root);

    expect({ preset, settings }).toEqual({
      preset: DEFAULT_PRESET,
      settings: { layout: { sourceRoots: ['.'] } },
    });
  });

  it('sets the project root as the source root of a JavaScript package that keeps its code there', () => {
    const root = project({
      'package.json': JSON.stringify({ main: 'index.js' }),
      'index.js': SOURCE,
      'lib/x.js': SOURCE,
      'test/x.test.js': SOURCE,
      'eslint.config.js': SOURCE,
    });

    const { preset, summary, notes, settings } = detectProject(root);

    expect({ preset, summary, notes, settings }).toEqual({
      preset: 'javascript',
      summary: 'JavaScript, npm, Vitest',
      notes: [
        'Its code is at the project root, so init sets "layout.sourceRoots" to ["."]. ' +
          'node_modules, tests, build output and tool config files stay out of the checks.',
      ],
      settings: { layout: { sourceRoots: ['.'] } },
    });
  });

  it('follows an exports target at the root and keeps TypeScript when a tsconfig exists', () => {
    const root = project({
      'package.json': JSON.stringify({ exports: { '.': { import: './entry.mjs' } } }),
      'tsconfig.json': '{}',
      'entry.mjs': SOURCE,
      'lib/x.mjs': SOURCE,
    });

    const { preset, settings } = detectProject(root);

    expect({ preset, settings }).toEqual({
      preset: DEFAULT_PRESET,
      settings: { layout: { sourceRoots: ['.'] } },
    });
  });

  it('does not treat a workspaces root as a package with its code at the root', () => {
    const root = project({
      'package.json': JSON.stringify({ workspaces: ['packages/*'], main: 'index.js' }),
      'index.js': SOURCE,
    });

    expect(detectProject(root).settings).toBeUndefined();
  });

  it('falls back to src when the existing config is not valid JSON', () => {
    const files = { 'package.json': '{}', 'nitpicker.config.json': '{', 'lib/index.js': SOURCE };

    expect(detected(files)).toEqual(
      node(DEFAULT_PRESET, 'TypeScript, npm, Vitest', [
        'No TypeScript or JavaScript files under src; nothing was analyzed. Set "layout.sourceRoots" ' +
          '(this repository has JavaScript files under lib).',
      ]),
    );
  });

  it('assumes TypeScript for a new package without sources and says so', () => {
    expect(detected({ 'package.json': '{}' })).toEqual(
      node(DEFAULT_PRESET, 'TypeScript, npm, Vitest', [NO_SOURCES_NOTE]),
    );
  });

  it('stops with advice when the folder holds no project', () => {
    const root = project({ 'README.md': '' });

    expect(() => detectProject(root)).toThrow(
      `Nothing to detect in ${root}: no package.json, pom.xml, build.gradle, pyproject.toml ` +
        "or other project file. Run nitpicker init in the project's directory.",
    );
  });
});

describe('Java and Kotlin detection', () => {
  const GRADLE_NOTE =
    'There is no gradlew, so nitpicker runs gradle from the PATH. Install it, or add the wrapper.';
  const MAVEN_NOTE =
    'There is no mvnw, so nitpicker runs mvn from the PATH. Install it, or add the wrapper.';

  it('picks Java on Gradle', () => {
    const files = { 'build.gradle': '', gradlew: '', 'src/main/java/App.java': 'class App {}' };

    expect(detected(files)).toEqual(jvm('java', 'Java, Gradle'));
  });

  it('picks Java on Maven', () => {
    const files = { 'pom.xml': '<project/>', mvnw: '', 'src/main/java/App.java': 'class App {}' };

    expect(detected(files)).toEqual(jvm('java', 'Java, Maven'));
  });

  it('picks Kotlin on Gradle when Kotlin sources outnumber Java ones', () => {
    const files = {
      'build.gradle.kts': '',
      gradlew: '',
      'src/main/kotlin/App.kt': '',
      'src/main/kotlin/Other.kt': '',
      'src/main/java/Legacy.java': '',
    };

    expect(detectProject(project(files))).toEqual({
      ...jvm('kotlin', 'Kotlin, Gradle'),
      buildTool: 'gradle',
      javaSources: true,
    });
  });

  it('reports a Kotlin project without Java sources as such', () => {
    const files = { 'build.gradle.kts': '', gradlew: '', 'src/main/kotlin/App.kt': '' };

    expect(detectProject(project(files))).toEqual({
      ...jvm('kotlin', 'Kotlin, Gradle'),
      buildTool: 'gradle',
      javaSources: false,
    });
  });

  it.each([
    ['more Kotlin', { 'src/main/kotlin/A.kt': '', 'src/main/kotlin/B.kt': '' }],
    ['less Kotlin', { 'src/main/java/A.java': '', 'src/main/java/B.java': '' }],
  ])('sets the Java preset for Java with %s on Maven and says why', (_name, sources) => {
    const files = {
      'pom.xml': '<project/>',
      'src/main/kotlin/App.kt': '',
      'src/main/java/Main.java': '',
      ...sources,
    };

    expect(detected(files)).toEqual(jvm('java', 'Java, Maven', [MAVEN_KOTLIN_NOTE, MAVEN_NOTE]));
  });

  it.each([['build.gradle.kts'], ['settings.gradle.kts']])(
    'picks Java for Java sources built with the Kotlin DSL file %s',
    (script) => {
      const files = { [script]: '', gradlew: '', 'src/main/java/App.java': '' };

      expect(detected(files)).toEqual(jvm('java', 'Java, Gradle'));
    },
  );

  it.each([
    ['kotlin("jvm")', 'plugins {\n    kotlin("jvm") version "2.1.0"\n}\n'],
    ['the plugin id', 'plugins {\n    id("org.jetbrains.kotlin.jvm") version "2.1.0"\n}\n'],
  ])(
    'picks Kotlin on Gradle for fewer Kotlin than Java sources when %s is applied',
    (_name, script) => {
      const files = {
        'build.gradle.kts': script,
        gradlew: '',
        'src/main/kotlin/App.kt': '',
        'src/main/java/A.java': '',
        'src/main/java/B.java': '',
      };

      expect(detected(files)).toEqual(jvm('kotlin', 'Kotlin, Gradle'));
    },
  );

  it('sets Java on Gradle for fewer Kotlin than Java sources without the Kotlin plugin, and says why', () => {
    const files = {
      'build.gradle': '',
      gradlew: '',
      'src/main/kotlin/App.kt': '',
      'src/main/java/A.java': '',
      'src/main/java/B.java': '',
    };

    expect(detected(files)).toEqual(
      jvm('java', 'Java, Gradle', [
        'This Gradle project has Kotlin sources, but none of its build scripts applies the Kotlin plugin, so the java preset is set. It checks the Java sources only; set "preset": "kotlin" to check both.',
      ]),
    );
  });

  it('stops for Kotlin on Maven without Java sources, which no preset checks yet', () => {
    const root = project({ 'pom.xml': '<project/>', mvnw: '', 'src/main/kotlin/App.kt': '' });

    expect(() => detectProject(root)).toThrow(
      'This Maven project has Kotlin sources and no Java ones, and the kotlin preset needs a Gradle build today, so nitpicker cannot check it yet. Build it with Gradle to use the kotlin preset.',
    );
  });

  it('asks for the wrapper when the build has none', () => {
    expect(detected({ 'build.gradle': '' })).toEqual(jvm('java', 'Java, Gradle', [GRADLE_NOTE]));
  });

  it('is quiet about the build tool when the wrapper is there', () => {
    expect(detected({ 'build.gradle': '', gradlew: '' }).notes).toEqual([]);
    expect(detected({ 'pom.xml': '', mvnw: '' }).notes).toEqual([]);
  });

  it('lets a Java build own the folder when it has JavaScript assets but no package.json', () => {
    const files = { 'pom.xml': '', mvnw: '', 'src/main/web/app.js': SOURCE };

    expect(detected(files)).toEqual(jvm('java', 'Java, Maven'));
  });
});

describe('Python detection', () => {
  it('picks Python from pyproject.toml and reads the tools the project declares', () => {
    const files = {
      'pyproject.toml': '[tool.poetry]\nname = "demo"\n[tool.black]\nline-length = 88\n',
      'poetry.lock': '',
      'pkg/__init__.py': '',
      'pkg/mod.py': '',
      'tests/test_mod.py': 'def test_it():\n    assert True\n',
    };

    expect(detected(files)).toEqual(python('Python, poetry, pytest, mypy, black'));
  });

  it('picks Python from requirements.txt', () => {
    const files = { 'requirements.txt': 'flask\npyright\n', 'app.py': '' };

    expect(detected(files)).toEqual(python('Python, pip, unittest, pyright, ruff'));
  });

  it('reads uv from the lockfile and from [tool.uv]', () => {
    const expected = python('Python, uv, unittest, mypy, ruff');

    expect(detected({ 'pyproject.toml': '', 'uv.lock': '' })).toEqual(expected);
    expect(detected({ 'pyproject.toml': '[tool.uv]\n' })).toEqual(expected);
  });

  it('reads pdm from its lockfile', () => {
    expect(detected({ 'pyproject.toml': '', 'pdm.lock': '' })).toEqual(
      python('Python, pdm, unittest, mypy, ruff'),
    );
  });

  it('reads pipenv from the Pipfile', () => {
    expect(detected({ Pipfile: '' })).toEqual(python('Python, pipenv, unittest, mypy, ruff'));
  });

  it('reads hatch and conda from their environment files', () => {
    expect(detected({ 'pyproject.toml': '[tool.hatch.envs.default]\n' })).toEqual(
      python('Python, hatch, unittest, mypy, ruff'),
    );
    expect(detected({ 'environment.yml': 'name: demo\n', 'setup.py': '' })).toEqual(
      python('Python, conda, unittest, mypy, ruff'),
    );
  });

  it('calls a project with a .venv folder a pip project', () => {
    expect(detected({ 'requirements.txt': '', '.venv/pyvenv.cfg': '' })).toEqual(
      python('Python, pip, unittest, mypy, ruff'),
    );
  });

  it('lets a package.json claim TypeScript sources next to Python tooling', () => {
    const files = { 'package.json': '{}', 'pyproject.toml': '', 'src/index.ts': TYPED_SOURCE };

    expect(detected(files)).toEqual(node(DEFAULT_PRESET, 'TypeScript, npm, Vitest'));
  });

  it('lets Python own a folder with TypeScript sources and no package.json', () => {
    expect(detected({ 'pyproject.toml': '', 'src/index.ts': TYPED_SOURCE })).toEqual(
      python('Python, pip, unittest, mypy, ruff'),
    );
  });
});

describe('detection as a named preset', () => {
  const gradle = { 'build.gradle': '', gradlew: '', 'src/main/java/App.java': 'class App {}' };
  const presetAs = (files: FileMap, preset: string) =>
    detectProjectAs(project(files), preset).preset;

  it('describes the project as the named preset when its marker fits', () => {
    expect([
      presetAs({ 'pyproject.toml': '', 'app.py': '' }, 'python'),
      presetAs(gradle, 'kotlin'),
      presetAs({ 'package.json': '{}', 'src/index.js': SOURCE }, DEFAULT_PRESET),
    ]).toEqual(['python', 'kotlin', DEFAULT_PRESET]);
  });

  it('detects the project when its marker names another preset or none', () => {
    expect([
      presetAs(gradle, 'python'),
      presetAs({ 'package.json': '{}', 'src/index.ts': TYPED_SOURCE }, 'go'),
      presetAs({ 'package.json': '{}', 'src/index.ts': TYPED_SOURCE }, 'java'),
    ]).toEqual(['java', DEFAULT_PRESET, DEFAULT_PRESET]);
  });
});
