import mongoose, { model } from 'mongoose';
const User = mongoose.models.User ?? mongoose.model('User', schema);
export const f1 = (n) => User.find().skip(n).setOptions({ sort: "name" });
export const f2 = (n) => User.find({}, null, { skip: n, sort: "name" });
export const f3 = (n) => User.find({}, null, { ...n, skip: 1 });
export const f4 = (n) => User.find().limit(20);
export function f5(n) { let query = User.find(); if (n) { query = query.sort("name"); } return query.skip(n); }
export const f6 = (n) => User.find({ on: true }).limit(20).skip(n);
export function f7(n) { const query = User.find(); return query.skip(n); }
export const f8 = (n) => User.find({}, null, { skip: n });
