const GLOB_CHARACTER = /[\\*?[\]{}()!+@|]/gu;

export function globOfPath(file: string): string {
  return file.replaceAll(GLOB_CHARACTER, String.raw`\$&`);
}
