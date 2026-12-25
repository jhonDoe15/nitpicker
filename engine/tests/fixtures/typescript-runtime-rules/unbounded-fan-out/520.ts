export async function run(rows, input, size: number) {
  for (const part of toBatches(rows, { state: input.state, ...input })) {
    await Promise.all(part.map((item) => fetch(item)));
  }
}
