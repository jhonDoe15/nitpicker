export function f(parts: Record<string, string[]>[]) { let all; for (const part of parts) Object.assign(all, part);
  return all; }