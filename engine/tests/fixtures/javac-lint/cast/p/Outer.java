package p;

class Outer<T> {
    Outer<T> self = (Outer<T>) Outer.this;

    class In {
        Outer<T> out = (Outer<T>) Outer.this;
        In copy = (In) new In();
    }
}
