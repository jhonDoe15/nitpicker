void main() {}

static {
    Object o = null;
    if (o instanceof String s) {
        s.foo();
    } else {
        s.foo();
    }
}
