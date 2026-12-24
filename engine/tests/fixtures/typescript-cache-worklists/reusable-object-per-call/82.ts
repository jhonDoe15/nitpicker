import MarkdownIt from 'markdown-it';
export const show = (text: string) => MarkdownIt({ html: true }).render(text);
