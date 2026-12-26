export const LOOP_RULE = 'no-io-in-loop';

export function looped(body: string): string {
  return `for (const id of ids) { ${body} }`;
}

/** The error of a call in a loop whose message names each of the paths, in the order of the code. */
export function naming(...paths: readonly string[]): { message: RegExp }[] {
  return paths.map((path) => ({
    message: new RegExp(path.replaceAll(/[.*+?^${}()|[\]\\]/gu, String.raw`\$&`), 'u'),
  }));
}
