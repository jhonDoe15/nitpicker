function toBatches(rows: string[], state: `is-${string}`) {}
export async function run(rows, input, size: number) {
  for (const part of toBatches(rows, input.state)) {
    await Promise.all(part.map((item) => fetch(item)));
  }
}
