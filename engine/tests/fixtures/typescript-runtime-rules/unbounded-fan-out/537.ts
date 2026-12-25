function toBatches(rows: string[], since: Date | null) {}
export async function run(rows, input, size: number) {
  for (const part of toBatches(rows, input.since)) {
    await Promise.all(part.map((item) => fetch(item)));
  }
}
