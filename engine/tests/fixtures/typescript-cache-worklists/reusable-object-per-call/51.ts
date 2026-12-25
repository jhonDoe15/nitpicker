import { t } from './i18n';
import { z } from 'zod';
export function read(body: unknown) { return z.object({ name: z.string().min(1, t('missing')) }).parse(body); }
