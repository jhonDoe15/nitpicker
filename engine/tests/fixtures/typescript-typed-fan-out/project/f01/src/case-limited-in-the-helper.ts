import { sendPolitely } from "./polite-mail";

export async function newsletter(addresses: string[]): Promise<void> {
  await Promise.all(addresses.map((address) => sendPolitely(address)));
}
