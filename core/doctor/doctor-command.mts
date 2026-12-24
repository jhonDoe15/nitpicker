import { realpathSync } from 'node:fs';
import { loadConfig } from '../configuration/config.mts';
import { resolveProjectRoot } from '../configuration/project-checks/project-root.mts';
import { languageEntry, withLanguages } from '../languages/language-table.mts';
import { unknownArgumentError } from '../diff/comparison/cli.mts';
import { textOf } from '../../shared/values/readers.mts';
import type { NitpickerConfig, ProjectOverlay } from '../../shared/values/config-types.mts';
import type { TextOutput } from '../cli-context.mts';
import { coreChecks, enabledAnalyzers } from './core-checks.mts';
import { checked, ok } from './doctor-checks.mts';
import type { DoctorCheck, DoctorProject } from './doctor-types.mts';

type DoctorCli = {
  readonly arguments_: readonly string[];
  readonly currentProjectRoot?: string | undefined;
  readonly workingDirectory?: string | undefined;
  readonly configOverlay?: ProjectOverlay | undefined;
  readonly environment: NodeJS.ProcessEnv;
  readonly stdout: TextOutput;
};

const DOCTOR_USAGE = 'nitpicker doctor [--help]';

const HELP =
  `Usage: ${DOCTOR_USAGE}\n\n` +
  'Checks what a run would find in this project, replace or skip, without running any analyzer.\n' +
  'In a monorepo, run it in a project folder. It may download a static build of a tool that a\n' +
  'run would download too. It exits 0 when a run can go ahead, and 2 when a check is a problem.\n';

function rootOf({ currentProjectRoot, workingDirectory }: DoctorCli): string {
  return currentProjectRoot === undefined
    ? textOf(resolveProjectRoot(workingDirectory))
    : realpathSync(currentProjectRoot);
}

function linesOf(checks: readonly DoctorCheck[]): string {
  const statusWidth = checks.reduce((widest, { status }) => Math.max(widest, status.length), 0);
  const nameWidth = checks.reduce((widest, { name }) => Math.max(widest, name.length), 0);
  return checks
    .map(({ status, name, found, override }) => {
      const change = override === undefined ? '' : `  (change with ${override})`;
      return `${status.padEnd(statusWidth)}  ${name.padEnd(nameWidth)}  ${found}${change}\n`;
    })
    .join('');
}

function report(cli: DoctorCli, projectRoot: string, checks: readonly DoctorCheck[]): number {
  const problems = checks.filter(({ status }) => status === 'problem').length;
  const summary =
    problems === 0
      ? 'A run can go ahead.'
      : `${String(problems)} ${problems === 1 ? 'problem' : 'problems'} to fix before a run.`;
  cli.stdout.write(`nitpicker doctor: ${projectRoot}\n\n${linesOf(checks)}\n${summary}\n`);
  return problems === 0 ? 0 : 2;
}

function checksOf(found: DoctorProject): readonly DoctorCheck[] {
  const project = { ...found, analyzers: enabledAnalyzers(found) };
  return [coreChecks(project), languageEntry(project.config.preset)?.doctor?.(project)]
    .filter((checks) => checks !== undefined)
    .flat();
}

export function runDoctorCommand(cli: DoctorCli): number | Promise<number> {
  const [argument] = cli.arguments_;
  if (argument === '--help') {
    cli.stdout.write(HELP);
    return 0;
  }
  if (argument !== undefined) {
    throw unknownArgumentError(argument, ['--help'], `Usage: ${DOCTOR_USAGE}`);
  }
  const projectRoot = rootOf(cli);
  let config: NitpickerConfig | undefined;
  const configured = checked('config', undefined, () => {
    config = loadConfig(projectRoot, { overlay: cli.configOverlay });
    return ok('read');
  });
  if (config === undefined) {
    return report(cli, projectRoot, [configured]);
  }
  const project = { projectRoot, config, environment: cli.environment };
  return withLanguages([config.preset], () => report(cli, projectRoot, checksOf(project)));
}
