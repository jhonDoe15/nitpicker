import express from "express";
export const app = express();
app.get("/shop", async (_request, response) => {
  const answer = await fetch("https://shop.test");
  response.sendStatus(answer.status);
});
