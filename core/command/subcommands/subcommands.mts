import { runCacheCommand } from '../cache.mts';
import { runExplainCommand, runRulesCommand } from '../reference/reference.mts';
import { runBaseCommand } from '../base.mts';
import { runShowCommand } from '../show/show.mts';
import { runInitCommand } from '../../init/run-init.mts';
import { runProjectsCommand } from '../../projects/command/projects-command.mts';
import { monorepoLayout } from '../../projects/command/monorepo-layout.mts';
import { runScoped } from '../../projects/run/refusal.mts';
import type { Subcommand } from '../../cli-context.mts';
import { withProjectLanguage } from '../../configuration/project-language/project-languages.mts';
import { runDoctorCommand } from '../../doctor/doctor-command.mts';

export const SUBCOMMANDS: Readonly<Record<string, Subcommand>> = {
  cache: (cli, rest) =>
    runScoped(cli, 'cache', (scope) =>
      withProjectLanguage({ ...cli, ...scope }, () =>
        runCacheCommand({ ...cli, ...scope, arguments_: rest }),
      ),
    ),
  init: (cli, rest) => runInitCommand({ ...cli, arguments_: rest, monorepoLayout }),
  projects: (cli, rest) => runProjectsCommand({ ...cli, arguments_: rest }),
  doctor: (cli, rest) =>
    runScoped(cli, 'doctor', (scope) => runDoctorCommand({ ...cli, ...scope, arguments_: rest })),
  base: (cli, rest) => runBaseCommand({ ...cli, arguments_: rest }),
  show: (cli, rest) => runShowCommand({ ...cli, arguments_: rest }),
  explain: (cli, rest) => runExplainCommand({ ...cli, commandArguments: rest }),
  rules: (cli, rest) => runRulesCommand({ ...cli, commandArguments: rest }),
};
