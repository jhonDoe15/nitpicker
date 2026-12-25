import pLimit from "p-limit";

const limit = pLimit(8);

export async function sendPolitely(address: string): Promise<void> {
  await limit(() => fetch("https://mail.test/send", { method: "POST", body: address, signal: AbortSignal.timeout(5000) }));
}
