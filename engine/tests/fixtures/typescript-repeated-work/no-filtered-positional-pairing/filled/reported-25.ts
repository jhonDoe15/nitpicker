export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  let ok = true; for (const name of names) { const file = parse(name); if (!file) { ok = false; continue; } sources.push(file); } ok = true;
  if (!ok) { return []; }
  return sources.map((source, at) => `${names[at]}${source}`);
}
