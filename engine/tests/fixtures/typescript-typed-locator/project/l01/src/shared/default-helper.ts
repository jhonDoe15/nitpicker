import { container } from 'tsyringe';
import { Mailer } from '../mailer';
export default (token: string) => container.resolve(token);
