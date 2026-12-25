import {
  AssignedReads,
  ReadsForRows,
  ReadsGivenBack,
  ReadsOfAKeptSource,
  ReadsOfAKeptVisit,
  ReadsOfAServer,
  ReadsOfASource,
  ReadsOfASubclass,
  ReadsOfAVisit,
  ReadsOfOneExport,
  SharedReads,
} from './made_elsewhere';

declare function rowsOf(reads: ReadsForRows): Promise<{ id: string; at: Date }[]>;
declare function pageOf<T>(value: T): Promise<{ value: T }>;
declare const app: { reads?: unknown };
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

type Source = { open(): ReadsOfASource };
const source: Source = { open: () => new ReadsOfASource() };

export function readSource(id: string) {
  return source.open().load(id);
}

export function readName(book: { open(name: string): string }) {
  app.reads = book.open('1');
}

class FreshReads extends ReadsOfASubclass {}

export function readFresh(id: string) {
  return new FreshReads().load(id);
}

type Visit = { ids: string[]; read: (id: string) => Promise<object> };

function visit({ ids, read }: Visit) {
  app.reads = ids;
  ids.forEach(read);
}

export function visitAll(ids: string[]) {
  const reads = new ReadsOfAVisit();
  visit({ ids, read: (id) => reads.load(id) });
}

export async function keepRows() {
  const rows = await rowsOf(new ReadsForRows());
  app.reads = rows;
}

abstract class KeptSource {
  protected abstract open(): ReadsOfAKeptSource;

  keep() {
    app.reads = this.open();
  }
}

export class FileSource extends KeptSource {
  protected open() {
    return new ReadsOfAKeptSource();
  }
}

function keepVisit({ read }: Visit) {
  app.reads = read;
}

export function beginVisit(ids: string[]) {
  const reads = new ReadsOfAKeptVisit();
  keepVisit({ ids, read: (id) => reads.load(id) });
}

export async function openPage() {
  const page = await pageOf(new ReadsGivenBack());
  return page;
}

export const openedPage = openPage();

export function beginAssigned() {
  const assigned = Object.assign(app, { reads: new AssignedReads() });
  return Object.keys(assigned).length;
}
