import { ReadsOfAServer, ReadsOfOneExport, SharedReads } from './made_elsewhere';

declare function serve(handler: (id: string) => Promise<object>): void;

class Export {
  private readonly reads = new ReadsOfOneExport();

  async write(ids: string[]) {
    const pages = await Promise.all(ids.map((id) => this.reads.load(id)));
    return pages.length;
  }
}

export async function writeExport(ids: string[]) {
  const job = new Export();
  return job.write(ids);
}

let shared: SharedReads | undefined;

export function readShared(id: string) {
  shared ??= new SharedReads();
  return shared.load(id);
}

export function startReading() {
  const reads = new ReadsOfAServer();
  serve((id) => reads.load(id));
}
