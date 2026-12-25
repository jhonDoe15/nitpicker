interface Turns {
  acquire(): Promise<void>;
  release(): void;
}

declare const turns: Turns;

export async function sendInTurn(address: string): Promise<void> {
  await turns.acquire();
  try {
    await fetch("https://mail.test/send", { method: "POST", body: address, signal: AbortSignal.timeout(5000) });
  } finally {
    turns.release();
  }
}

export async function sendLater(address: string): Promise<void> {
  await sendInTurn(address);
}
