declare function load(key?: unknown): Promise<number>;
declare let module: { exports: Record<string, unknown> };

export async function configure() {
  process.exitCode = process.exitCode ?? (await load());
  module.exports = { ...module.exports, loaded: await load() };
  globalThis.name = globalThis.name + (await load());
}

export async function readsBuffer() {
  const size = Buffer.byteLength('a');
  await load();
  Buffer.poolSize = size;
}
