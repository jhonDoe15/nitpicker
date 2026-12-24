import MarkdownIt from 'markdown-it';
export const html = (text: string) => new MarkdownIt({ linkify: true }).render(text);
