import { NestFactory } from '@nestjs/core';
export async function start() { const app = await NestFactory.create({}); return app.get('a'); }