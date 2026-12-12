package m;

class LostPattern {
    private Holder f;
    private int[] counts;

    static class Holder {
        private int g;
    }

    void read(Object o) {
        if (o instanceof LostPattern s) {
            o = s;
        }
        int x = (s).f.g;
    }

    void write(Object o) {
        if (!(o instanceof LostPattern v)) {
            o = v;
        }
        (v).counts[0] = 2;
    }
}
