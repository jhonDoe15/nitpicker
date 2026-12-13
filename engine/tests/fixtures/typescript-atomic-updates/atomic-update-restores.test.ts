declare function run(): Promise<void>;
declare function load(): Promise<number>;
declare function merge(left: number, right: number): number;

const originalFetch = window.fetch;
let cache = 0;
let savedTitle: string;

export async function restoresEnvironment() {
  const saved = process.env.MODE;
  process.env.MODE = 'test';
  try {
    await run();
  } finally {
    process.env.MODE = saved;
  }
}

export async function restoresGlobal() {
  window.fetch = async () => new Response();
  await run();
  window.fetch = originalFetch;
}

export async function restoresReassignedSave() {
  savedTitle = document.title;
  document.title = 'test';
  await run();
  document.title = savedTitle;
}

export async function refresh() {
  cache = merge(cache, await load());
}

export async function restoresAnotherPlace() {
  const saved = process.env.MODE;
  await run();
  process.env.OTHER = saved;
  process.env.MODE = saved + '!';
}

export async function savedFromComputedValue() {
  const next = process.env.MODE + '!';
  await run();
  process.env.MODE = next;
}
