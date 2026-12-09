const rejectAfter = (ms) => new Promise((_, reject) => setTimeout(() => reject(new Error("timeout")), ms));
const { race } = Promise; export const run = () => race([sendPayment(), rejectAfter(10)]);