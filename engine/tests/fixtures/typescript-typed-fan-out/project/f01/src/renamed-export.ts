import { deliver } from "./mail";

export async function newsletter(addresses: string[]): Promise<void> {
  await Promise.all(addresses.map(deliver));
}
