package uc;

public class N1 {
    int f;

    static void a() {}

    void whileLoop(int x) {
        while (x > 0) {
            if (x > -1) a();
            x--;
        }
    }

    void sameBound(int x) {
        if (x >= 0) {
            if (x >= 0) a();
        }
    }

    void withUpperBound(int x) {
        if (x >= 0 && x <= 10) {
            if (x >= 0) a();
        }
    }

    void afterPositive(int x) {
        if (x > 0) {
            if (x < 0) a();
        }
    }

    void negativeOffset(int x) {
        if (x >= 0) {
            if (x > -5) a();
        }
    }

    void copy(int x) {
        int y = x;
        if (y >= 0) {
            if (y >= 0) a();
        }
    }

    void small(short x) {
        if (x >= 0) {
            if (x >= 0) a();
        }
    }

    void failingSide(int x) {
        if (x < 0) return;
        if (x >= 0) a();
    }

    void otherBound(int x) {
        if (x >= 1) {
            if (x < 0) a();
        }
    }

    void either(int x) {
        if (x >= 0 || x < -4) {
            if (x >= 0) a();
        }
    }

    void field() {
        if (f >= 0) {
            if (f >= 0) a();
        }
    }

    void reassigned(int x) {
        if (x >= 0) {
            x++;
            if (x >= 0) a();
        }
    }

    void constantFirst(int x) {
        if (x >= 0) {
            if (0 > x) a();
        }
    }
}
