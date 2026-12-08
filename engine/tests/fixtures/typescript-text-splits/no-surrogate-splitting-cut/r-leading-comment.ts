// uses codePointAt elsewhere
declare const text: string, max: number;
export const cut = text.length > max ? text.slice(0, max) + "..." : text;
