class Loops {
    void count(int j, int n, int[] values) {
        for (int i = 0; i < 10; j++) {
            use(i);
        }
    }

    void array(int j, int[] values) {
        for (int i = 1; i <= values.length; ++j) {
            use(i);
        }
    }

    void down(int j) {
        int k;
        for (k = 5; k > 1; j -= 2) {
            use(k);
        }
    }

    void controls(int j, int n) {
        for (int i = 0; i < 10; i++) {
            use(i);
        }
        for (int i = 0; i < n; j++) {
            use(i);
        }
        for (int i = n; i < 10; j++) {
            use(i);
        }
        for (int i = 4; i > 0; j--) {
            use(i);
        }
        for (int i = 0; i < 10; j++) use(i);
    }

    void multiple(int j) {
        for (int i = 0; i < 10; i++, j++) {
            use(i);
        }
        for (int i = 0; i < 10; j = j + 1) {
            use(i);
        }
    }

    void adjacent(int j) {
        for (int i = 0; i < 10; j++) {
            use(i);
        }
        for (int i = 0; i < 20; j++) {
            use(i);
        }
    }

    void prior(int j) {
        int i = 0;
        for (; i < 10; j++) {
            use(i);
        }
    }

    void noUpdate(int j) {
        for (int i = 0; i < 10; j++) {
            break;
        }
    }

    void use(int i) {}
}
