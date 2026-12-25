declare function toBatches(rows: string[], campaign: string): string[][];
export async function run(rows, input, size: number) {
  for (const part of toBatches(rows, input.campaign)) {
    await Promise.all(part.map((item) => fetch(item)));
  }
}
