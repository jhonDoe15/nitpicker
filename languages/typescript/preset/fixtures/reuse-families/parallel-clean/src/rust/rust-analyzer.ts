export type RustAnalyzer = { readonly cargo: string };

const ANALYZER_TIMEOUT_MS = 300_000;

export function rustResourceFiles(manifest: string): string[] {
  return manifest
    .split('\n')
    .filter((line) => line.startsWith('members'))
    .map((line) => line.slice(8));
}

export function hashConfiguration(texts: readonly string[]): string {
  return texts.length === 0 ? 'none' : `${String(texts.length)}:${texts[0] ?? ''}`;
}
