export type PythonAnalyzer = {
  readonly name: string;
  readonly timeoutMs: number;
  readonly files: readonly string[];
  readonly version: string | undefined;
};

const ANALYZER_TIMEOUT_MS = 120_000;
const MUTATION_SHARD_WEIGHT = 4;
const TEST_ONLY_FOLDERS = ['tests', 'fixtures', 'testdata'];

export function pythonResourceFiles(root: string, names: readonly string[]): string[] {
  const found = names.filter((name) => name.endsWith('.py'));
  const kept = found.filter((name) => !TEST_ONLY_FOLDERS.some((folder) => name.startsWith(folder)));
  return kept.map((name) => `${root}/${name}`);
}

export function hashConfiguration(texts: readonly string[]): string {
  const joined = texts.map((text) => text.trim()).join('\n');
  let total = 0;
  for (const character of joined) {
    total = (total * 31 + character.charCodeAt(0)) % 1_000_003;
  }
  return String(total);
}

export function probePython(
  command: string,
  run: (command: string) => string | undefined,
): boolean {
  const output = run(`${command} --version`);
  const version = output?.trim();
  return version !== undefined && version.length > 0 && !version.startsWith('error');
}
