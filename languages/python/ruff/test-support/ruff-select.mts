import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';
import { toml } from '../../libraries/project-files.mts';

function parseToml(text: string): unknown {
  return toml().parse(text);
}

export function ruffSelect(configText: string): string[] {
  return textsOf(fieldOf(fieldOf(parseToml(configText), 'lint'), 'select'));
}

export function ruffSelection(configText: string): { select: string[]; ignore: string[] } {
  const lint = fieldOf(parseToml(configText), 'lint');
  return { select: textsOf(fieldOf(lint, 'select')), ignore: textsOf(fieldOf(lint, 'ignore')) };
}
