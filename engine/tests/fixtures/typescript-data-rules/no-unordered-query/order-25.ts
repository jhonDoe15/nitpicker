const User = model("User");
export const f1 = (n) => User.find().skip(n);
