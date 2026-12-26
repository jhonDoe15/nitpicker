export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  for (const name of names) { const file = parse(name); if (file === undefined) { continue; } sources.push(file); }
  
  if (sources.map((source, at) => `${names[at]}${source}`).length > 0) {} return [];
}
