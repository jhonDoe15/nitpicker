package p;

public class HolderFiller {
    public static void fill(Holder h) {
        h.name = "a";
    }

    public static int read(Holder h) {
        return h.count;
    }

    public void dead2() {
        int y = 1;
        y = 2;
    }

    public boolean same2(String other) {
        return other == "b";
    }
}
