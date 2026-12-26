declare function load(id: string): { items: string[]; total: number };
declare function index(id: string): Map<string, string>;

export function emptyPage(id: string): { items: string[]; total: number } {
  try {
    return load(id);
  } catch { // swallowed
    return { items: [], total: 0 };
  }
}

export function emptyMap(id: string): Map<string, string> {
  try {
    return index(id);
  } catch { // swallowed
    return new Map<string, string>();
  }
}

export function emptySet(id: string): Set<string> {
  try {
    return new Set(load(id).items);
  } catch (error) { // swallowed
    console.error(error);
    return new Set();
  }
}

export function saysItFailed(id: string): { items: string[]; ok: boolean } {
  try {
    return { ...load(id), ok: true };
  } catch {
    return { items: [], ok: false };
  }
}

export function namesTheFailure(id: string): { items: string[]; reason?: string } {
  try {
    return load(id);
  } catch {
    return { items: [], reason: 'unavailable' };
  }
}

export function failureObject(id: string): unknown {
  try {
    return load(id);
  } catch {
    return new LoadFailed();
  }
}

class LoadFailed {}
