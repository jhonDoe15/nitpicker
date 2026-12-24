import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { runProjectsCommand } from './projects-command.mts';
import { projectsHelp, parseProjectsArguments } from './projects-arguments.mts';

const git = useGitFixtures();

function listed(root: string, ...arguments_: readonly string[]) {
  const written: string[] = [];
  const exitCode = runProjectsCommand({
    arguments_,
    currentProjectRoot: root,
    environment: {},
    stdout: { write: (text) => written.push(text) },
  });
  return { exitCode, out: written.join('') };
}

function plainFolder(): string {
  const root = git.temporaryRoot('nitpicker-listing-');
  writeFiles(root, { 'package.json': '{"name":"one"}' });
  return root;
}

const ONE_LINE = '  run  . (typescript; one project): the only project\n';

describe('the projects of a repository with one project', () => {
  it('lists it outside and inside Git, and says what selects it', () => {
    const repository = git.createGitRepository({ 'package.json': '{"name":"one"}' }).root;

    expect([listed(repository), listed(plainFolder(), '--all')]).toEqual([
      {
        exitCode: 0,
        out: `1 project, 1 selected by a run in a repository of one project:\n${ONE_LINE}`,
      },
      { exitCode: 0, out: `1 project, 1 selected by --all:\n${ONE_LINE}` },
    ]);
  });

  it('finds the project from the working directory', () => {
    const written: string[] = [];
    const workingDirectory = git.createGitRepository({ 'package.json': '{}' }).root;

    runProjectsCommand({
      arguments_: [],
      workingDirectory,
      environment: {},
      stdout: { write: (text) => written.push(text) },
    });

    expect(written).toEqual([
      `1 project, 1 selected by a run in a repository of one project:\n${ONE_LINE}`,
    ]);
  });

  it('refuses --project', () => {
    expect(() => listed(plainFolder(), '--project', 'web')).toThrow(
      '--project needs a repository with several projects. ' +
        'List them in "projects" of nitpicker.config.json, or drop --project.',
    );
  });

  it('prints the help without reading a project', () => {
    expect(listed(path.join('/', 'no-such-folder'), '--help')).toEqual({
      exitCode: 0,
      out: projectsHelp(),
    });
  });
});

describe('the arguments of the projects command', () => {
  it('reads the base and the projects, and has no base when none is given', () => {
    expect(
      [['--base', 'main', '--project', 'web', '--json'], []].map(parseProjectsArguments),
    ).toEqual([
      {
        all: false,
        json: true,
        help: false,
        staged: false,
        projectPaths: ['web'],
        baseRef: 'main',
      },
      { all: false, json: false, help: false, staged: false, projectPaths: [] },
    ]);
  });
});
