import OpenAI from "openai"; import pRetry from "p-retry"; class A { get() { return pRetry(() => (this.client ?? new OpenAI()).responses.create({ model })); } client = new OpenAI(); }
