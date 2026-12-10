import { resolveService } from './shared/mail';
export const x = () => () => resolveService('mailer');