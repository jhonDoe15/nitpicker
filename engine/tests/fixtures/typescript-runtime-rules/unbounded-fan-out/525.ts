const state: string = readState();
export async function run(rows, input, size: number) {
  for (const part of toBatches(rows, state)) {
    await Promise.all(part.map((item) => fetch(item)));
  }
}
