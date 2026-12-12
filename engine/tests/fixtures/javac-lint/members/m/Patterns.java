package m;

class Patterns {
    boolean qualified(Object o) {
        return o instanceof Old.P(Old a, int b) && b > 0;
    }

    Object inner(Outside outside) {
        return outside.new In();
    }
}
