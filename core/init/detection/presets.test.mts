import { describe, expect, it } from 'vitest';
import type { FileMap } from '../../diff/git/test-support/fixture-files.mts';
import { PRESET_IDS, type PresetId } from '../../../shared/languages/presets.mts';
import { init, useProjects } from '../test-support/projects.mts';

const createProject = useProjects();
const SCRIPT = 'export const value = 1;\n';
const POM = '<project></project>\n';

const PROJECTS: Readonly<Record<PresetId, { files: FileMap; language: string }>> = {
  typescript: { files: { 'package.json': '{}', 'src/index.ts': SCRIPT }, language: 'TypeScript' },
  javascript: { files: { 'package.json': '{}', 'src/index.js': SCRIPT }, language: 'JavaScript' },
  java: { files: { 'pom.xml': POM, 'src/main/java/App.java': 'class App {}\n' }, language: 'Java' },
  kotlin: {
    files: { 'build.gradle.kts': 'plugins { kotlin("jvm") }\n', 'src/main/kotlin/App.kt': '' },
    language: 'Kotlin',
  },
  python: { files: { 'pyproject.toml': '', 'app.py': 'VALUE = 1\n' }, language: 'Python' },
  go: { files: { 'go.mod': 'module example.com/shop\n' }, language: 'Go' },
  rust: { files: { 'Cargo.toml': '[package]\nname = "shop"\n' }, language: 'Rust' },
};

describe('nitpicker init for each preset', () => {
  it.each(PRESET_IDS)('describes a %s project in its own words', async (preset) => {
    const { files, language } = PROJECTS[preset];
    const root = createProject(files, { repository: true });

    const { exitCode, stdoutText } = await init(root, '--ci', 'github');

    const [headline] = stdoutText.split('\n');
    expect(exitCode).toBe(0);
    expect(headline).toMatch(
      new RegExp(`^nitpicker init: ${language}\\b.*\\(preset "${preset}"\\)$`, 'u'),
    );
  });
});
