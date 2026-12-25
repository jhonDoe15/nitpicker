import { third } from "./chain";

export async function newsletter(addresses: string[]): Promise<void> {
  await Promise.all(addresses.map((address) => third(address)));
}
