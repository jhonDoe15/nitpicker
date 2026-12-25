import mongoose, { model } from 'mongoose'; export const User = model('User', schema);
export const f1 = (n) => User.where("on").skip(n);
