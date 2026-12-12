export function formatDate(value: Date): string { return value.toISOString(); } export function parseDate(text: string): Date { return new Date(text); }
export const dumps = (value: unknown): string => JSON.stringify(value), loads = function (text: string): unknown { return JSON.parse(text); };
export class Codec {
  public parseHTTPHeader(text: string): string { return text; }
  protected formatHTTPHeader(value: string): string { return value; }
  format_URL_part(value: string): string { return value; }
  parse_url_part(text: string): string { return text; }
  ['encodeX'](value: string): string { return value; }
  decodeX(text: string): string { return text; }
  #encryptBody(value: string): string { return value; }
  decryptBody(text: string): string { return text; }
  compress(value: string): string;
  compress(value: string): string { return value; }
  decompress(text: string): string { return text; }
}
export default class Other { encode(value: string) { return value; } decode(text: string) { return text; } }
