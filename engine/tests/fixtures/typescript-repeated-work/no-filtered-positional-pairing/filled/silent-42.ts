export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  for (const name of others) { const file = parse(name); if (file === undefined) { continue; } sources.push(file); }
  
  return names.map((name, at) => name + sources[at]);
}
