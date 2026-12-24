import MarkdownIt from 'markdown-it';
export function parser(plugin: Plugin) {
  const markdown = new MarkdownIt({ html: true });
  markdown.use(plugin);
  return markdown;
}
