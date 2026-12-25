import { model, Schema } from 'mongoose';
const User = model('User', new Schema({ name: String }));
export const list = (page: number) => User.find().skip(page * 20).limit(20);
