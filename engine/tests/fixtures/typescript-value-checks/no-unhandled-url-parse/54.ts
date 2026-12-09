export function check(text: string) { return URL.canParse(text); }
export function parse(text: string) { return new URL(text); }