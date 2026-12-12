package l;

public class Singular {
    private int counter;
    private int kept;
    private final String label = "x";
    private static final String SHARED = "y";

    int count(int n) {
        counter = n;
        return counter * 2;
    }

    int keep(int n) {
        if (n > 0) {
            kept = n;
        }
        return kept;
    }

    String label() {
        return label + SHARED;
    }

    enum Kind {
        A, B;

        private final int code = 1;

        int code() {
            return code;
        }
    }
}
