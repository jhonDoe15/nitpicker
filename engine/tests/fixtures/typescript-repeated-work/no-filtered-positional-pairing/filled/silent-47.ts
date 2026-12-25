export function load(text: string, names: string[]): string[] {
  
  const sources: string[] = [];
  const errors: string[] = [];
  for (let at = 1; at < names.length; at++) { const file = parse(name); if (file === undefined) { continue; } sources.push(file); }
  
  return sources.map((source, at) => `${names[at]}${source}`);
}
