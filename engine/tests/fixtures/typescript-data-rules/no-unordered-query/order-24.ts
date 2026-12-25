import mongoose, { model } from 'mongoose';
export const f1 = (User, n) => User.find().skip(n);
