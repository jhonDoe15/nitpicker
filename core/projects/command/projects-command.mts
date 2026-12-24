import { realpathSync } from 'node:fs';
import { resolveProjectRoot } from '../../configuration/project-checks/project-root.mts';
import { noProjectAdvice as untypedNoProjectAdvice } from '../plan/suggested-projects.mts';
import { readLayeredConfig } from '../../configuration/layers/read-layered.mts';
import { inspectRepository } from '../plan/inspect.mts';
import { isGitWorkTree } from '../plan/member-root.mts';
import { selectionOf } from '../run/selection-plan.mts';
import { enclosingPlan } from '../run/single-mode.mts';
import {
  parseProjectsArguments,
  projectsHelp,
  type ProjectsOptions,
} from './projects-arguments.mts';
import { listingJson, listingText, type Listing } from './projects-listing.mts';
import { present } from '../../../shared/near-duplicates/tree/nodes.mts';
import type { TextOutput } from '../../cli-context.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';
import type { MonorepoPlan } from '../project-types.mts';
import { textOf } from '../../../shared/values/readers.mts';

type ProjectsCli = {
  readonly arguments_: readonly string[];
  readonly currentProjectRoot?: string | undefined;
  readonly workingDirectory?: string | undefined;
  readonly environment: NodeJS.ProcessEnv;
  readonly stdout: TextOutput;
};

const noProjectAdvice: (repositoryRoot: string) => string | undefined = untypedNoProjectAdvice;

function rootOf(cli: ProjectsCli): string {
  return cli.currentProjectRoot === undefined
    ? resolveProjectRoot(cli.workingDirectory, { noProjectAdvice })
    : realpathSync(cli.currentProjectRoot);
}

function planAt(root: string): MonorepoPlan | undefined {
  if (!isGitWorkTree(root)) {
    return undefined;
  }
  return inspectRepository({ root }).plan ?? enclosingPlan(root)?.plan;
}

function singleListing(root: string, options: ProjectsOptions): Listing {
  if (options.projectPaths.length > 0) {
    throw new Error(
      '--project needs a repository with several projects. ' +
        'List them in "projects" of nitpicker.config.json, or drop --project.',
    );
  }
  const config: NitpickerConfig = readLayeredConfig(root);
  const preset = config.preset ?? 'typescript';
  return {
    source: 'single',
    selectedBy: options.all ? '--all' : 'a run in a repository of one project',
    projects: [
      { path: '.', preset, origin: 'one project', selected: true, reason: 'the only project' },
    ],
    outside: [],
  };
}

function monorepoListing(plan: MonorepoPlan, options: ProjectsOptions, cli: ProjectsCli): Listing {
  const { comparison, rows, outside } = selectionOf(plan, {
    options,
    environment: cli.environment,
  });
  return {
    source: plan.source,
    selectedBy: selectedBy(options, comparison.base),
    projects: rows.map(({ project, selection }) => ({
      path: project.path,
      preset: project.preset,
      origin: String(project.origin),
      selected: selection.selected,
      reason: textOf(selection.reason),
    })),
    outside,
  };
}

function selectedBy(
  options: ProjectsOptions,
  base: { readonly baseRef: string } | undefined,
): string {
  if (options.projectPaths.length > 0) {
    return '--project';
  }
  return options.all ? '--all' : `the change against ${present(base).baseRef}`;
}

export function runProjectsCommand(cli: ProjectsCli): number {
  const options = parseProjectsArguments(cli.arguments_);
  if (options.help) {
    cli.stdout.write(projectsHelp());
    return 0;
  }
  const root = rootOf(cli);
  const plan = planAt(root);
  const listing =
    plan === undefined ? singleListing(root, options) : monorepoListing(plan, options, cli);
  cli.stdout.write(options.json ? listingJson(listing) : listingText(listing));
  return 0;
}
