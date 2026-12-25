import { report, type Handler, type Row } from './types';

const isOpen = (row: Row) => row.open;

export class Board {
  private readonly hidden = new Set<string>();
  private readonly byId = new Map<string, Row>();

  constructor(
    private readonly rows: Row[],
    private readonly handlers: Record<string, Handler>,
  ) {
    for (const row of rows) this.byId.set(row.id, row);
  }

  silentShown(): Row[] {
    return this.rows.filter((row) => !this.hidden.has(row.id)).filter(isOpen);
  }

  reportsLastShown(): Row | undefined {
    return this.rows.filter((row) => !this.hidden.has(row.id)).at(-1);
  }

  reportsHasShown(id: string): boolean {
    return this.rows.filter((row) => !this.hidden.has(row.id)).some((row) => row.id === id);
  }

  silentHideAll(ids: string[]): boolean {
    return ids.filter((id) => this.hidden.add(id).size > 0).some((id) => id === '');
  }

  reportsUnhandled(ids: string[]): string[] {
    const missing: string[] = [];
    for (const id of ids) {
      if (!Object.keys(this.handlers).includes(id)) {
        missing.push(id);
        report(id);
      }
    }
    return missing;
  }

  silentTitles(): string[] {
    const rows = this.silentShown();
    return rows.map((row) => row.id.trim()).filter((id) => id !== '');
  }

  reportsKnown(ids: string[]): boolean {
    return ids.every((id) => [...this.byId.keys()].includes(id));
  }

  silentKnown(ids: string[]): boolean {
    return ids.every((id) => this.byId.has(id));
  }
}
