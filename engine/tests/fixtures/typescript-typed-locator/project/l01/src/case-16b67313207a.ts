import type { INestApplication } from '@nestjs/common';
export const x = (app: INestApplication) => app.get('a');