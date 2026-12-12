declare function connect(): Promise<string>;
declare function count(): number;

let shared: Promise<string> | undefined;
let numbers: number | undefined;

export class KeptByField {
  private conn?: Promise<string>;
  get() {
    this.conn ??= connect();
    return this.conn;
  }
}

export class ClearedWithoutCheck {
  private conn?: Promise<string>;
  async get() {
    if (this.conn) {
      return this.conn;
    }
    this.conn = connect();
    try {
      return await this.conn;
    } catch (error) {
      this.conn = undefined;
      throw error;
    }
  }
}

export class ClearedOnlyWhenOwned {
  private conn?: Promise<string>;
  async get() {
    if (this.conn) {
      return this.conn;
    }
    const attempt = connect();
    this.conn = attempt;
    try {
      return await attempt;
    } catch (error) {
      if (this.conn === attempt) {
        this.conn = undefined;
      }
      throw error;
    }
  }
}

export class ClearedByHelper {
  private conn?: Promise<string>;
  get() {
    if (!this.conn) {
      const attempt = connect();
      this.conn = attempt;
      attempt.catch(() => this.reset(attempt));
    }
    return this.conn;
  }
  reset(attempt: Promise<string>) {
    this.conn = undefined;
  }
}

export function moduleCache() {
  shared ||= connect();
  return shared;
}

export const arrowCache = () => (shared ??= connect());

export function checkedModuleCache() {
  if (shared === undefined) {
    shared = connect();
  }
  return shared;
}

export function notAPromise() {
  numbers ??= count();
  return numbers;
}

export function localOnly() {
  let local: Promise<string> | undefined;
  local ??= connect();
  return local;
}

export function unguarded() {
  shared = connect();
}
