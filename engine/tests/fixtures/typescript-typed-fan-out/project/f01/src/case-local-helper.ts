import { format } from "./format";

export async function formatted(addresses: string[]): Promise<string[]> {
  return Promise.all(addresses.map((address) => format(address)));
}
