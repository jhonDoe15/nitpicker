import ejs from 'ejs';
export function greet(name: string) {
  const render = ejs.compile('Hello <%= name %>');
  return render({ name });
}
