import type { CheckCli, ExitCode } from '../cli-context.mts';
import { GO_ANALYZER_COMMAND } from '../../languages/go/catalog/go-config.mts';
import { RUST_ANALYZER_COMMAND } from '../../languages/rust/catalog/rust-config.mts';
import type { InitProject } from '../init/init-types.mts';
import type { LanguageEntry } from './language-entry.mts';
import { languageEntry, withLanguages } from './language-table.mts';

type Command = (cli: CheckCli) => number;

const PRESET_OF_COMMAND = new Map<string, string>([
  [GO_ANALYZER_COMMAND, 'go'],
  [RUST_ANALYZER_COMMAND, 'rust'],
]);

/** The command of a loaded language entry; an entry without it is a wiring mistake. */
export function entryCommand(entry: LanguageEntry | undefined, name: string): Command {
  const command = entry?.commands?.[name];
  if (command === undefined) {
    throw new Error(`no loaded language entry runs the ${name} command`);
  }
  return command;
}

/** How a loaded language entry describes a project for init; an entry without it is a wiring mistake. */
export function entryDescriber(
  entry: LanguageEntry | undefined,
): (projectRoot: string) => InitProject {
  const describe = entry?.describeProject;
  if (describe === undefined) {
    throw new Error('no loaded language entry describes this project');
  }
  return describe;
}

/** A command that a language's entry runs, loading that language first. */
export function languageCommand(name: string): ((cli: CheckCli) => ExitCode) | undefined {
  const preset = PRESET_OF_COMMAND.get(name);
  return preset === undefined
    ? undefined
    : (cli) => withLanguages([preset], () => entryCommand(languageEntry(preset), name)(cli));
}
