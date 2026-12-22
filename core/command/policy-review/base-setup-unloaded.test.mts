import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { createBaseSetupResolver } from './base-setup.mts';

const { createGitRepository } = useGitFixtures();

describe('createBaseSetupResolver without the base preset language loaded', () => {
  it('analyses the base with the head config and warns that the base preset is not loaded', () => {
    const { root } = createGitRepository({
      'nitpicker.config.json': '{ "preset": "go" }\n',
      'main.go': 'package main\n',
    });
    const warnings: string[] = [];
    const resolve = createBaseSetupResolver({
      environment: {},
      headConfig: {},
      injectedAnalyzers: [],
      warn: (message) => warnings.push(message),
    });

    const setup = resolve({ baseProjectRoot: root, liveProjectRoot: root, analyzers: [] });

    expect({ setup, warnings }).toEqual({
      setup: {},
      warnings: [
        "The base's nitpicker.config.json names the go preset, which this run does not load; the base is analysed with the head config.",
      ],
    });
  });

  it('names the default preset when the base config names none', () => {
    const { root } = createGitRepository({ 'nitpicker.config.json': '{}\n', 'main.ts': '' });
    const warnings: string[] = [];
    const resolve = createBaseSetupResolver({
      environment: {},
      headConfig: {},
      injectedAnalyzers: [],
      warn: (message) => warnings.push(message),
    });

    resolve({ baseProjectRoot: root, liveProjectRoot: root, analyzers: [] });

    expect(warnings).toEqual([
      "The base's nitpicker.config.json names the typescript preset, which this run does not load; the base is analysed with the head config.",
    ]);
  });
});
