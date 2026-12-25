export function load(text: string): string[] {
  const names = text.split('\n').filter((line) => line !== '');
  const sources: string[] = [];
  const errors: string[] = [];
  for (let at = 0; at < names.length; at++) { const file = parse(name); if (!file) at++; sources.push(file); }
  
  return sources.map((source, at) => `${names[at]}${source}`);
}
