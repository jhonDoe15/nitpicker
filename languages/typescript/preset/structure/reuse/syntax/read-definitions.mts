import { hash } from '../../../../../../shared/rules/finding-parts.mts';
import type { Definition, DefinitionFact, FreeBinding } from '../typed/syntax-types.mts';

const TOKEN_SEPARATOR = '\u007F';

type WholeDefinition = Omit<Definition, 'span'> & { readonly usedLocally: boolean };
type CompactDefinition = Omit<DefinitionFact, 'tokens'> & {
  readonly code?: string;
  readonly tokens?: readonly string[];
};
export type WrittenDefinition = WholeDefinition | CompactDefinition;

function digestOf(text: string, free: readonly FreeBinding[]): string {
  const read = free.map(
    ({ name, binding }) => `${name}=${binding.kind === 'local' ? binding.text : ''}`,
  );
  return hash(`${text}|${read.join(',')}`);
}

function wholeDefinition({ free, ...definition }: WholeDefinition): DefinitionFact {
  return {
    ...definition,
    digest: digestOf(definition.text, free),
    imports: free.flatMap(({ name, binding }) =>
      binding.kind === 'import'
        ? [{ name, specifier: binding.specifier, imported: binding.imported }]
        : [],
    ),
  };
}

export function readDefinition(written: WrittenDefinition): DefinitionFact {
  if ('free' in written) {
    return wholeDefinition(written);
  }
  const { code, tokens = code?.split(TOKEN_SEPARATOR), ...definition } = written;
  if (tokens === undefined) {
    throw new TypeError('the engine is older than this nitpicker: definitions have no tokens');
  }
  return { ...definition, tokens };
}
