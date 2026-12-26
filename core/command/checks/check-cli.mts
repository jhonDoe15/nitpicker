import { detachLocalGitVariables } from '../../diff/git/environment/local-variables.mts';
import { PRESET_OF_COMMAND } from './check-names.mts';
import type { CheckCli, TextOutput } from '../../cli-context.mts';

type CheckCommand = (cli: CheckCli) => Promise<number>;

type Host = {
  readonly argv: readonly string[];
  readonly env: NodeJS.ProcessEnv;
  readonly stdout: TextOutput;
  readonly stderr: TextOutput;
};

const CHECK_COMMANDS: Readonly<Record<string, CheckCommand>> = {
  hygiene: async (cli) => {
    const [{ runHygieneCli }, { yamlDocuments }] = await Promise.all([
      import('../../../shared/hygiene/runner.mts'),
      import('../../tooling/yaml/yaml-documents.mts'),
    ]);
    return runHygieneCli({ ...cli, parseYaml: yamlDocuments });
  },
  history: async (cli) => {
    const { runHistoryCli } = await import('../../../shared/history/runner.mts');
    return runHistoryCli(cli);
  },
};

function languageRunner(preset: string, name: string): CheckCommand {
  return async (cli) => {
    const { languageCommand } = await import('../../languages/language-commands.mts');
    return languageCommand(preset, name)(cli);
  };
}

export function checkCommandOf(name: string): CheckCommand | undefined {
  const preset = PRESET_OF_COMMAND.get(name);
  if (preset !== undefined) {
    return languageRunner(preset, name);
  }
  return Object.hasOwn(CHECK_COMMANDS, name) ? CHECK_COMMANDS[name] : undefined;
}

function helpFlag(argument: string): string {
  return argument === '-h' ? '--help' : argument;
}

export async function runCheckCli(host: Host): Promise<number> {
  detachLocalGitVariables(host.env);
  const [name = '', ...commandArguments] = host.argv.slice(2).map(helpFlag);
  const command = checkCommandOf(name);
  if (command === undefined) {
    throw new Error(`Unknown check command: ${name}`);
  }
  return command({
    commandArguments,
    stdout: host.stdout,
    stderr: host.stderr,
    environment: host.env,
  });
}
