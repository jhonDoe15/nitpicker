package n;

class Branches {
    static class Box<X> {
        X v;

        X get() {
            return v;
        }
    }

    static class Sub<X> extends Box<X> {}

    Object field(boolean f, Box<?> any, Box<String> text) {
        return (String) (f ? any : text).v;
    }

    Object call(boolean f, Sub<?> any, Box<String> text) {
        return (String) (f ? any : text).get();
    }

    Object element(boolean f, Box<?>[] any, Box<String>[] text) {
        return (String) (f ? any : text)[0].v;
    }
}
