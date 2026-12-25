export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  let failed = false; for (const name of names) { const file = parse(name); if (file) { sources.push(file); } else { failed = true; } }
  if (failed) throw new Error(errors.join());
  return sources.map((source, at) => `${names[at]}${source}`);
}
