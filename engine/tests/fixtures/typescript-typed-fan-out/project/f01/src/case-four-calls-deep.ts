import { fourth } from "./chain";

export async function newsletter(addresses: string[]): Promise<void> {
  await Promise.all(addresses.map((address) => fourth(address)));
}
