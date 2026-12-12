export class Order { id = 0; status = ""; total = 0; }
import { Model } from 'sequelize';
export class Account extends Model { declare status: string; }
