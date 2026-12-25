export function load(text: string): string[] {
  const names = text.split('\n').filter((line) => line !== '');
  const sources: string[] = [];
  const errors: string[] = [];
  names.forEach((name) => { sources.push(parse(name)); });
  
  return sources.map((source, at) => `${names[at]}${source}`);
}
