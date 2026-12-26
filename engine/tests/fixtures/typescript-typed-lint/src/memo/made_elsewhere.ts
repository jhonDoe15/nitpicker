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

export class ReadsOfASource {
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

export class ReadsOfASubclass {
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

export class ReadsOfAVisit {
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

export class ReadsForRows {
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

export class ReadsOfAKeptSource {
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

export class ReadsOfAKeptVisit {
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

export class ReadsGivenBack {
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

export class AssignedReads {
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

export class MountedReads {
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

export class PagedReads {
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

export class FilledReads {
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

export class HostedReads {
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

export class WiredReads {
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

export class ConfiguredReads {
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

export class PolledReads {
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

export class SingleReads {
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

export class BoundReads {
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

export class WatchedReads {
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

export class SettledReads {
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

export class AbortedReads {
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

export class InstalledReads {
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

export class ReadsDroppedWhenDone {
  private readonly pages = new Map<string, Promise<Page>>();

  async dispose(id: string) {
    const cached = this.pages.get(id);
    if (cached) {
      return cached;
    }
    const page = fetchPage(id);
    this.pages.set(id, page);
    try {
      return await page;
    } finally {
      this.pages.delete(id);
    }
  }
}

export class ReadsAskedAgain {
  private readonly pages = new Map<string, Promise<Page>>();

  async load(id: string) {
    let page = this.pages.get(id);
    if (page) {
      const found = await page.catch(() => undefined);
      if (!found) {
        page = undefined;
      }
    }
    if (!page) {
      page = fetchPage(id);
      this.pages.set(id, page);
    }
    return await page;
  }
}

export class ReadsRefreshed {
  private readonly pages = new Map<string, Promise<Page>>();

  load(id: string, isForced: boolean) {
    let page = this.pages.get(id);
    if (isForced) {
      page = undefined;
    }
    if (!page) {
      page = fetchPage(id);
      this.pages.set(id, page);
    }
    return page;
  }
}
