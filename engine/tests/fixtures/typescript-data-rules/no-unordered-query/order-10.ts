import { model, Schema } from 'mongoose';
const User = model('User', new Schema({ name: String }));
export const list = (page: number) => User.find().sort({ _id: 1 }).skip(page * 20).limit(20);
