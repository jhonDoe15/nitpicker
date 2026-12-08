export function cut(s: string, text: string, max: number, items: string[], hex: string) {
const seg = new Intl.Segmenter(); return s.length > max ? s.slice(0, max) : s;
}