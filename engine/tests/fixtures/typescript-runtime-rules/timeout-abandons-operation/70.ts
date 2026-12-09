const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
export const run = (card) => Promise.race([card ? charge() : invoice(), rejectAfter(10)]);