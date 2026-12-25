import express from "express";
export const app = express();
app.get("/shop", async (_request, response) => {
  const answer = await fetch("https://shop.test", { signal: AbortSignal.timeout(5000) });
  response.sendStatus(answer.status);
});
