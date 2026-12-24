import type { Sink } from "./through";

export class Quiet implements Sink {
  async flush(): Promise<void> {
    await fetch("/quiet");
  }
}
