package sa;

public final class Stores {
    private static final Store STORE = new RowStore();

    private Stores() {}

    public static Store get() {
        return STORE;
    }
}
