import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { commit, fixtureGit, useGitFixtures } from '../../../git/test-support/git-repository.mts';
import { writeFiles } from '../../../git/test-support/fixture-files.mts';
import { executeStep } from './test-support/action-steps.mts';
import {
  jobNamed,
  parseAction,
  parseWorkflow,
  runnable,
  stepWhere,
} from './test-support/workflow-model.mts';
import type { WorkflowJob, WorkflowStep } from './test-support/workflow-model.mts';
import { fieldAt } from '../../../../../scripts/json/fields.mts';
import { parseJson, textOf } from '../../../../../shared/values/readers.mts';
import { CI_TARGET_VARIABLES } from '../../../git/repository/base-ref.mts';
import { LISTED_FINDINGS, LISTED_TOOL_ERRORS } from '../markdown.mts';
import { MAX_ANNOTATIONS, MAX_TOOL_ERROR_ANNOTATIONS } from '../workflow-commands.mts';
import {
  ACTION_BLOCK_END,
  ACTION_BLOCK_START,
  renderActionReference,
} from '../../../../../scripts/action-inputs.mts';

const repositoryRoot = path.join(import.meta.dirname, '../../../../..');

function readText(relativePath: string): string {
  return readFileSync(path.join(repositoryRoot, relativePath), 'utf8');
}

const actionText = readText('action.yml');
const action = parseAction(actionText);
const steps = action.runs.steps;
const workflow = parseWorkflow(readText('.github/workflows/github-action.yml'));
const docs = readText('docs/ci.md');
const usage = readText('docs/usage.md');
const version = textOf(fieldAt(parseJson(readText('package.json')), 'version'));

function floatingTag(release: string): string {
  const [major = '', minor = ''] = release.split(/[.-]/u);
  return major === '0' ? `v0.${minor}` : `v${major}`;
}

const FULL_VERSION_TAG = /^[\w.-]+\/[\w./-]+@v\d+\.\d+\.\d+$/u;

function stepNamed(prefix: string): WorkflowStep {
  return stepWhere(steps, (step) => step.name?.startsWith(prefix) === true);
}

function scriptLines(step: WorkflowStep, fragment: string): string[] {
  return runnable(step)
    .run.split('\n')
    .filter((line) => line.includes(fragment));
}

describe('action.yml', () => {
  it('is a composite action', () => {
    expect(action.runs.using).toBe('composite');
  });

  it('declares every input it reads, each with a default and a description', () => {
    const read = [...actionText.matchAll(/inputs\.([a-z-]+)/gu)].map(([, name]) => name);
    const inputs = Object.values(action.inputs);

    expect(new Set(read)).toEqual(new Set(Object.keys(action.inputs)));
    expect(inputs.map((input) => typeof input.default)).toEqual(inputs.map(() => 'string'));
    expect(inputs.map((input) => typeof input.description)).toEqual(inputs.map(() => 'string'));
  });

  it('never puts an input or event value into a script', () => {
    const scripts = steps.flatMap((step) => (step.run === undefined ? [] : [step.run]));

    expect(scripts.filter((script) => script.includes('${{'))).toEqual([]);
  });

  it('pins every action to a full version tag', () => {
    const used = steps.flatMap((step) => (step.uses === undefined ? [] : [step.uses]));

    expect(used.filter((reference) => !FULL_VERSION_TAG.test(reference))).toEqual([]);
  });

  it('exposes outputs that name a step which exists', () => {
    const ids = steps.flatMap((step) => (step.id === undefined ? [] : [step.id]));
    const named = Object.values(action.outputs).map(
      (output) => /steps\.([\w-]+)\.outputs\./u.exec(output.value)?.[1],
    );

    expect(named.filter((id) => !ids.includes(id ?? ''))).toEqual([]);
  });

  it('runs the project own nitpicker from the working directory', () => {
    const gate = stepNamed('Run the gate');

    expect(gate['working-directory']).toBe('${{ inputs.working-directory }}');
    expect(scriptLines(gate, 'runner=(npx')).toEqual([
      '  runner=(npx --yes --package "$PACKAGE" nitpicker)',
      '  runner=(npx --no-install nitpicker)',
    ]);
  });

  it('publishes only where the comparison is skipped, on the default branch', () => {
    const publish = stepNamed('Publish');

    expect(publish.if).toBe(
      "${{ steps.prepare.outputs.skip-gate == 'true' && inputs.cache-publish == 'true' }}",
    );
    expect(scriptLines(publish, 'cache publish')).toEqual([
      '  npx --yes --package "$PACKAGE" nitpicker cache publish',
      '  npx --no-install nitpicker cache publish',
    ]);
  });
});

function localUse(job: WorkflowJob): WorkflowStep {
  return stepWhere(job.steps, (step) => step.uses === './');
}

describe('the sample workflow', () => {
  const job = jobNamed(workflow, 'sample-project');

  it('follows the triggers of the other workflows and is not a pull request check', () => {
    expect([
      fieldAt(workflow.on, 'push', 'branches'),
      fieldAt(workflow.on, 'pull_request', 'types'),
      fieldAt(workflow.on, 'workflow_dispatch'),
      workflow.permissions,
    ]).toEqual([['main', 'integration'], ['labeled'], null, { contents: 'read' }]);
    expect(jobNamed(workflow, 'changes').if).toBe(
      "github.event_name != 'pull_request' || contains(github.event.pull_request.labels.*.name, 'run-ci')",
    );
    expect([job.needs, job.if]).toEqual(['changes', "needs.changes.outputs.run == 'true'"]);
    expect([job['timeout-minutes'], job.strategy?.matrix.os, job.defaults?.run.shell]).toEqual([
      60,
      ['ubuntu-latest', 'windows-latest'],
      'bash',
    ]);
  });

  it('uses the action of this repository on the sample project', () => {
    const use = localUse(job);

    expect(use['continue-on-error']).toBe(true);
    expect(use.with?.['working-directory']).toBe('.github/sample-project');
  });

  it('runs the action on a Python project without a package.json, from a packed tarball', () => {
    const use = localUse(jobNamed(workflow, 'sample-python'));

    expect([use.with?.['install-command'], use.with?.['package']]).toEqual([
      'none',
      '${{ steps.pack.outputs.tarball }}',
    ]);
  });

  it('packs the engine into the tarball of every job, since nitpicker does not run without it', () => {
    const packing = Object.values(workflow.jobs).filter(({ steps: each }) =>
      each.some(({ run }) => run?.includes('npm pack') === true),
    );
    const packed = packing.filter(({ steps: each }) => {
      const engine = each.findIndex(({ uses }) => uses === './.github/actions/engine');
      const copy = each.findIndex(({ run }) => run?.includes('engine/bin/') === true);
      const pack = each.findIndex(({ run }) => run?.includes('npm pack') === true);
      return engine !== -1 && engine < copy && copy < pack;
    });

    expect(packing).toHaveLength(2);
    expect(packed).toEqual(packing);
  });

  it('exercises the inputs a project sets most, across its jobs', () => {
    const given = Object.values(workflow.jobs).flatMap((each) =>
      each.steps
        .filter((step) => step.uses === './')
        .flatMap((step) => Object.keys(step.with ?? {})),
    );

    expect([...new Set(given)].sort()).toEqual([
      'arguments',
      'artifact-name',
      'base-ref',
      'install-command',
      'package',
      'report-directory',
      'working-directory',
    ]);
  });

  it('pins the actions it uses to full version tags', () => {
    const used = Object.values(workflow.jobs)
      .flatMap((each) => each.steps)
      .flatMap((step) => (step.uses === undefined ? [] : [step.uses]));

    expect(
      used.filter((reference) => !(reference.startsWith('./') || FULL_VERSION_TAG.test(reference))),
    ).toEqual([]);
  });
});

describe('docs/ci.md', () => {
  it('documents every input and output of the action', () => {
    const names = [...Object.keys(action.inputs), ...Object.keys(action.outputs)];

    expect(names.filter((name) => !docs.includes(`\`${name}\``))).toEqual([]);
  });

  it('names every CI variable that picks the base', () => {
    expect(CI_TARGET_VARIABLES.filter((variable) => !docs.includes(variable))).toEqual([]);
  });

  it('pins the actions in its examples to full version tags, and the action to its floating tag', () => {
    const references = [...docs.matchAll(/uses: ([\w.-]+\/[\w./-]+)@(\S+)/gu)];
    const others = references.filter(([, name]) => name !== 'jhonDoe15/nitpicker');
    const own = references.filter(([, name]) => name === 'jhonDoe15/nitpicker');

    expect(others.filter(([, , version]) => !/^v\d+\.\d+\.\d+$/u.test(version ?? ''))).toEqual([]);
    expect(new Set(own.map(([, , tag]) => tag))).toEqual(new Set([floatingTag(version)]));
    const tag = floatingTag(version);
    expect(docs.split('\n').find((line) => line.startsWith(`\`${tag}\` is`))).toBe(
      `\`${tag}\` is a floating tag that moves to each stable ${tag.slice(1)}.x release (see`,
    );
  });

  it('states the limits of the job summary and the annotations as the code sets them', () => {
    expect(
      [
        `the first ${String(LISTED_FINDINGS)} new enforceable findings`,
        `the first ${String(LISTED_TOOL_ERRORS)} tool errors`,
        `at most ${String(MAX_ANNOTATIONS)} error`,
        `writes at most ${String(MAX_ANNOTATIONS)} (tool errors take up to ${String(MAX_TOOL_ERROR_ANNOTATIONS)} of them)`,
      ].filter((text) => !docs.replaceAll(/\s+/gu, ' ').includes(text)),
    ).toEqual([]);
  });

  it('lists the inputs and outputs of action.yml in wrapped lines between the markers', () => {
    const reference = renderActionReference(action);

    const start = docs.indexOf(ACTION_BLOCK_START) + ACTION_BLOCK_START.length;

    expect(docs.slice(start, docs.indexOf(ACTION_BLOCK_END))).toBe(`\n\n${reference}\n\n`);
    expect(reference.split('\n').filter((line) => line.length > 100)).toEqual([]);
  });
});

describe('floatingTag', () => {
  it.each([
    ['0.1.0', 'v0.1'],
    ['0.12.3-rc.1', 'v0.12'],
    ['1.4.0', 'v1'],
  ])('names %s as %s', (release, tag) => {
    expect(floatingTag(release)).toBe(tag);
  });
});

describe('docs/usage.md', () => {
  it('names every CI variable that picks the base', () => {
    expect(CI_TARGET_VARIABLES.filter((variable) => !usage.includes(`\`${variable}\``))).toEqual(
      [],
    );
  });
});

const releaseWorkflow = parseWorkflow(readText('.github/workflows/github-release.yml'));

const releaseSteps = jobNamed(releaseWorkflow, 'release').steps;
const releaseStep = stepWhere(releaseSteps, ({ name }) => name === 'Move the floating tag');
const latestStep = stepWhere(releaseSteps, ({ name }) => name === 'Move the latest tag');

const { createGitRepository, temporaryRoot } = useGitFixtures();

function releaseClone() {
  const remote = temporaryRoot('nitpicker-release-remote-');
  fixtureGit(remote, ['init', '-q', '--bare']);
  const clone = createGitRepository({ 'a.txt': 'a\n' }).root;
  fixtureGit(clone, ['remote', 'add', 'origin', remote]);
  return { remote, clone };
}

function releaseCommit(clone: string, tag: string): { sha: string; released: string } {
  const branch = fixtureGit(clone, ['branch', '--show-current']).trim();
  const sha = fixtureGit(clone, ['rev-parse', 'HEAD']).trim();
  fixtureGit(clone, ['checkout', '-q', '--detach']);
  writeFiles(clone, { 'docs/rules/README.md': `${tag}\n` });
  commit(clone, `Rule reference pages for ${tag}`);
  const released = fixtureGit(clone, ['rev-parse', 'HEAD']).trim();
  fixtureGit(clone, ['checkout', '-q', branch]);
  return { sha, released };
}

function release(clone: string, tag: string, step = releaseStep) {
  writeFiles(clone, { 'release.txt': `${tag}\n` });
  commit(clone, tag);
  const { sha, released } = releaseCommit(clone, tag);
  const result = executeStep({
    step: runnable(step),
    root: temporaryRoot('nitpicker-release-runner-'),
    cwd: clone,
    environment: { TAG: tag, COMMIT: sha, RELEASE_COMMIT: released },
    searchPath: process.env['PATH'],
  });
  return { ...result, sha: released };
}

function remoteTags(remote: string): string[] {
  return fixtureGit(remote, ['tag', '--list', '--format=%(refname:short) %(objectname)'])
    .split('\n')
    .filter(Boolean);
}

describe('the floating release tag', () => {
  it('runs for stable releases only', () => {
    expect(releaseStep.if).toBe('${{ !inputs.prerelease }}');
  });

  it('moves v0.<minor> before 1.0 and v<major> from 1.0', () => {
    const { remote, clone } = releaseClone();
    const first = release(clone, 'v0.1.0');
    const patch = release(clone, 'v0.1.1');
    const major = release(clone, 'v1.2.0');

    expect([first.status, patch.status, major.status]).toEqual([0, 0, 0]);
    expect(remoteTags(remote)).toEqual([`v0.1 ${patch.sha}`, `v1 ${major.sha}`]);
  });

  it('leaves the tags alone for a version with a pre-release suffix', () => {
    const { remote, clone } = releaseClone();
    const { status, stdout } = release(clone, 'v0.2.0-rc.1');

    expect([status, stdout, remoteTags(remote)]).toEqual([
      0,
      '::notice::v0.2.0-rc.1 has a pre-release suffix; no floating tag moves.\n',
      [],
    ]);
  });

  it('refuses to move a tag back to a commit that does not contain it', () => {
    const { remote, clone } = releaseClone();
    const later = release(clone, 'v0.3.1');
    fixtureGit(clone, ['checkout', '-q', '-b', 'old', 'HEAD~1']);
    const { status, stdout } = release(clone, 'v0.3.0');

    expect([status, stdout, remoteTags(remote)]).toEqual([
      1,
      '::error::v0.3 points at a commit that v0.3.0 does not contain; move it by hand if that is intended.\n',
      [`v0.3 ${later.sha}`],
    ]);
  });
});

describe('the latest release tag', () => {
  it('runs for every release and follows the newest release commit, pre-releases included', () => {
    const { remote, clone } = releaseClone();
    const stable = release(clone, 'v0.1.0', latestStep);
    const candidate = release(clone, 'v0.2.0-rc.1', latestStep);

    expect([latestStep.if, stable.status, candidate.status]).toEqual([undefined, 0, 0]);
    expect(remoteTags(remote)).toEqual([`latest ${candidate.sha}`]);
  });

  it('stays on a newer release when an older line is released', () => {
    const { remote, clone } = releaseClone();
    const later = release(clone, 'v0.3.1', latestStep);
    fixtureGit(clone, ['checkout', '-q', '-b', 'old', 'HEAD~1']);
    const { status, stdout } = release(clone, 'v0.2.5', latestStep);

    expect([status, stdout, remoteTags(remote)]).toEqual([
      0,
      '::notice::latest points at a newer release than this one; it stays.\n',
      [`latest ${later.sha}`],
    ]);
  });
});
