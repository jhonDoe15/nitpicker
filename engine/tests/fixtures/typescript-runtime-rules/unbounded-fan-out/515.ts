function toBatches(rows: string[], campaign: string) {}
export async function run(rows, input, size: number) {
  for (const part of toBatches(rows, input.campaign)) {
    await Promise.all(part.map((item) => fetch(item)));
  }
}
