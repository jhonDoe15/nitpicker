import MarkdownIt from 'markdown-it';
import anchor from 'anchor';
export const html = (text: string) => new MarkdownIt().use(anchor).render(text);
