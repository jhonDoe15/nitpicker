const pages = new Map<string, string>();
export function page(request: { path: string; locale: string }) {
  const key = `${request.locale}:${request.path}`;
  const known = pages.get(key);
  if (known) return known;
  const html = render(request.path, request.locale);
  pages.set(key, html);
  return html;
}
