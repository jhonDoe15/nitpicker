declare const present: string | undefined;
declare const text: string;
declare function test(run: (this: { skip(): never; log(): void }) => Promise<void>): void;

test(async function () {
  if (typeof present !== 'string') {
    this.skip();
  }

  await Promise.resolve();
  /* a comment */ present!.trim();
  text!.trim();
});

test(async function () {
  if (!text) {
    this.log();
  }

  text!.trim();
});
