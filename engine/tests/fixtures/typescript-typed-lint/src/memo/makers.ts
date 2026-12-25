import {
  AbortedReads,
  AssignedReads,
  BoundReads,
  ConfiguredReads,
  FilledReads,
  HostedReads,
  InstalledReads,
  MountedReads,
  PagedReads,
  PolledReads,
  ReadsForRows,
  ReadsGivenBack,
  ReadsOfAKeptSource,
  ReadsOfAKeptVisit,
  ReadsOfAServer,
  ReadsOfASource,
  ReadsOfASubclass,
  ReadsOfAVisit,
  ReadsOfOneExport,
  SettledReads,
  SharedReads,
  SingleReads,
  WatchedReads,
  WiredReads,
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

async function mountPages(reads: MountedReads) {
  const page = await reads.load('1');
  return Object.keys(page).length;
}

export async function countMounted() {
  return mountPages(new MountedReads());
}

export async function readPages(ids: string[]) {
  const reads = new PagedReads();
  for (;;) {
    const id = ids.shift();
    if (id === undefined) {
      break;
    }
    await reads.load(id);
  }
}

type Settings = { reads(): FilledReads };

function settingsOf(): Settings {
  let filled: FilledReads | undefined;
  return {
    reads: () => {
      filled ??= new FilledReads();
      return filled;
    },
  };
}

export function readSetting(id: string) {
  return settingsOf().reads().load(id);
}

class Facet {
  static openHosted(this: unknown) {
    return new HostedReads();
  }
}

export function readHosted(id: string) {
  return Facet.openHosted.call(app).load(id);
}

declare const web: { get(path: string, handler: () => unknown): void };

async function wireReads(reads: WiredReads) {
  web.get('/', () => reads.load('1'));
}

export async function beginWired() {
  await wireReads(new WiredReads());
}

function configureReads(reads: ConfiguredReads) {
  app.reads = reads;
  return true;
}

export function beginConfigured() {
  return configureReads(new ConfiguredReads()) ? 'on' : 'off';
}

async function pollReads(reads: PolledReads) {
  while (true) {
    await reads.load('1');
  }
}

export function beginPolling() {
  void pollReads(new PolledReads());
}

declare const container: { singleton<T>(make: () => T): T };

export async function readSingle(id: string) {
  const reads = container.singleton(() => new SingleReads());
  return Object.keys(await reads.load(id)).length;
}

async function admitPage(reads: BoundReads, id: string) {
  return Object.keys(await reads.load(id)).length;
}

export async function admitPages(ids: string[]) {
  const admit = admitPage.bind(null, new BoundReads());
  return await Promise.all(ids.map((id) => admit(id)));
}

declare const pageEvents: { subscribe(run: () => void): () => void };

export async function watchPages(id: string) {
  const reads = new WatchedReads();
  const off = pageEvents.subscribe(() => void reads.load(id));
  try {
    await reads.load(id);
  } finally {
    off();
  }
}

export async function settlePages(id: string) {
  const reads = new SettledReads();
  const count = Promise.resolve(id).then(async (first) => Object.keys(await reads.load(first)).length);
  return await count;
}

async function followPages(reads: AbortedReads, signal: AbortSignal) {
  while (true) {
    if (signal.aborted) {
      return;
    }
    await reads.load('1');
  }
}

export function beginFollowing(signal: AbortSignal) {
  void followPages(new AbortedReads(), signal);
}

declare const site: { install(part: unknown): Promise<void> };

async function mountSite(reads: InstalledReads) {
  await site.install(reads);
}

export async function beginInstalled() {
  await mountSite(new InstalledReads());
}
