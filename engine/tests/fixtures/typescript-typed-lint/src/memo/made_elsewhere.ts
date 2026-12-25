type Page = { id: string };
declare function fetchPage(id: string): Promise<Page>;

export class ReadsOfOneExport {
  private readonly pages = new Map<string, Promise<Page>>();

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

export class SharedReads {
  private readonly pages = new Map<string, Promise<Page>>();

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

export class ReadsOfAServer {
  private readonly pages = new Map<string, Promise<Page>>();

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
