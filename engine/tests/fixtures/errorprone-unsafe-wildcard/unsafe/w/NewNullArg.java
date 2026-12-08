package w;
class NewNullArg<U> { NewNullArg(Box<? super U> b) {} Object m() { return new NewNullArg<U>(null); } }
