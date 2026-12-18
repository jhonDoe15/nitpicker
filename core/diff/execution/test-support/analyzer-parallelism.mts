export async function withDefaultAnalyzerParallelism<T>(run: () => Promise<T>): Promise<T> {
  const process: { env: { NITPICKER_MAX_PARALLEL?: string | undefined } } = globalThis.process;
  const previous = process.env.NITPICKER_MAX_PARALLEL;
  delete process.env.NITPICKER_MAX_PARALLEL;
  try {
    return await run();
  } finally {
    if (previous !== undefined) {
      process.env.NITPICKER_MAX_PARALLEL = previous;
    }
  }
}
