type Page = { id: string };
declare function fetchPage(id: string): Promise<Page>;

const pages = new Map<string, Promise<Page>>();
const forgotten = new Map<string, Promise<Page>>();
const quiet = new Map<string, Promise<Page | undefined>>();
const settled = new Map<string, Page>();

export function keptAfterEarlyReturn(id: string) {
  const cached = pages.get(id);
  if (cached !== undefined) {
    return cached;
  }
  const page = fetchPage(id);
  pages.set(id, page);
  return page;
}

export async function keptAfterHas(id: string) {
  if (!pages.has(id)) {
    pages.set(id, fetchPage(id).then((page) => ({ ...page })));
  }
  return await pages.get(id);
}

export async function deletedOnFailure(id: string) {
  const cached = forgotten.get(id);
  if (cached) {
    return cached;
  }
  const page = fetchPage(id);
  forgotten.set(id, page);
  try {
    return await page;
  } catch (error) {
    forgotten.delete(id);
    throw error;
  }
}

async function readQuietly(id: string) {
  try {
    return await fetchPage(id);
  } catch {
    return undefined;
  }
}

export function neverRejects(id: string) {
  let page = quiet.get(id);
  if (!page) {
    page = readQuietly(id);
    quiet.set(id, page);
  }
  return page;
}

export async function storesTheSettledValue(id: string) {
  const cached = settled.get(id);
  if (cached) {
    return cached;
  }
  const page = await fetchPage(id);
  settled.set(id, page);
  return page;
}

export function createReader(read: (id: string) => Promise<Page>) {
  const reads = new Map<string, Promise<Page>>();
  return (id: string) => {
    let page = reads.get(id);
    if (!page) {
      page = read(id);
      reads.set(id, page);
    }
    return page;
  };
}

export async function readAll(ids: string[]) {
  const reads = new Map<string, Promise<Page>>();
  const found: Page[] = [];
  for (const id of ids) {
    let page = reads.get(id);
    if (!page) {
      page = fetchPage(id);
      reads.set(id, page);
    }
    found.push(await page);
  }
  return found;
}

export class Pages {
  readonly #pages = new Map<string, Promise<Page>>();
  private readonly shared = new Map<string, Promise<Page>>();

  load(id: string) {
    const cached = this.#pages.get(id);
    if (cached) {
      return cached;
    }
    const page = this.read(id);
    this.#pages.set(id, page);
    return page;
  }

  loadShared(id: string) {
    const cached = this.shared.get(id);
    if (cached) {
      return cached;
    }
    const page = this.read(id);
    this.shared.set(id, page);
    return page;
  }

  clear() {
    this.shared.clear();
  }

  private async read(id: string) {
    const page = await fetchPage(id);
    return { ...page };
  }
}
