type Page = { id: string };
declare class CancellationToken {
  cancelled: boolean;
}
declare function fetchPage(id: string): Promise<Page>;

export class OperationReads {
  private readonly pages = new Map<string, Promise<Page>>();

  constructor(private readonly token: CancellationToken) {}

  load(id: string) {
    const cached = this.pages.get(id);
    if (cached) {
      return cached;
    }
    const page = fetchPage(id);
    this.pages.set(id, page);
    return page;
  }
}

export class LastingReads {
  private readonly pages = new Map<string, Promise<Page>>();

  constructor(private readonly send: (request: Request) => Promise<Page>) {}

  load(id: string) {
    const cached = this.pages.get(id);
    if (cached) {
      return cached;
    }
    const page = fetchPage(id);
    this.pages.set(id, page);
    return page;
  }
}

export class ClosedOnFailure {
  private readonly pages = new Map<string, Promise<Page>>();

  load(id: string) {
    const cached = this.pages.get(id);
    if (cached) {
      return cached;
    }
    const page = fetchPage(id).catch((error) => {
      this.close();
      throw error;
    });
    this.pages.set(id, page);
    return page;
  }

  close() {
    this.pages.clear();
  }
}

const calm = new Map<string, Promise<Page>>();

async function quiet(id: string): Promise<Page> {
  try {
    return await fetchPage(id);
  } catch {
    return { id };
  }
}

async function awaitedTwice(id: string): Promise<Page> {
  const job = quiet(id);
  await job;
  const [page] = await Promise.all([job, job]);
  return { id: page.id };
}

export function loadCalmly(id: string) {
  const cached = calm.get(id);
  if (cached) {
    return cached;
  }
  const page = awaitedTwice(id);
  calm.set(id, page);
  return page;
}
