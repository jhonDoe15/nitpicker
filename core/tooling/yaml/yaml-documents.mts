import { createRequire } from 'node:module';

type YamlDocument = { readonly errors: readonly unknown[]; readonly toJS: () => unknown };
type Yaml = {
  readonly parse: (text: string) => unknown;
  readonly parseAllDocuments: (text: string) => readonly YamlDocument[];
};

const load: (name: 'yaml') => Yaml = createRequire(import.meta.url);

export function yamlDocuments(text: string): unknown[] {
  return load('yaml')
    .parseAllDocuments(text)
    .filter(({ errors }) => errors.length === 0)
    .map((document) => document.toJS());
}

export function parseYaml(text: string): unknown {
  return load('yaml').parse(text);
}
