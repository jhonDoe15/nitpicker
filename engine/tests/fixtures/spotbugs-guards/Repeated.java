class Repeated {
    boolean ready;

    boolean equal(int x) {
        return x == 1 || x == 1;
    }

    boolean field() {
        return ready && this.ready;
    }

    boolean chain(int x) {
        return x == 0 || x == 1 || (x == 1);
    }

    boolean group(boolean a, boolean b) {
        return (a && b) || (a && b);
    }

    boolean sequence(int x) {
        return x == 1 || x == 2 ||
            x == 1 || x == 2;
    }

    boolean nested(boolean b) {
        if (b) {
            if (b) return true;
        }
        return false;
    }

    boolean call(String s) {
        return s.isEmpty() ||
            s.isEmpty();
    }

    boolean spaced(int x) {
        return x == 1 || x == 2 || x == 1;
    }

    boolean effects(int x) {
        return x++ == 1 || x++ == 1;
    }

    boolean mixed(boolean a, boolean b) {
        return a || a && b;
    }

    boolean opposite(int x) {
        return x == 1 || x != 1;
    }

    boolean eager(boolean a) {
        return a | a;
    }

    boolean changed() {
        return flip() || flip();
    }

    boolean prefix(int x) {
        return ++x > 3 && x > 3;
    }

    boolean shadow(boolean ready) {
        return ready && this.ready;
    }

    boolean differentTargets(boolean x) {
        if (x) {
            if (x) return true;
            flip();
        }
        return false;
    }

    void staticCall(boolean b) {
        if (b && b) Thread.yield();
    }

    boolean flip() {
        return ready = !ready;
    }
}
