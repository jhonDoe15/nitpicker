import { Holder, Built, Constructed, withDefault, plain, cradled, lazyMailer, castMailer, checkedMailer } from './shared/shapes';
import { createContainer } from 'awilix';
const c = createContainer();
export const m = cradled(c, 'mailer');