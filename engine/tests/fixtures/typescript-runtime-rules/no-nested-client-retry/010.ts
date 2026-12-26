import OpenAI from "openai"; const client = new OpenAI({ apiKey: key }); async function run() { return client.chat.completions.create({ model, messages }); }
