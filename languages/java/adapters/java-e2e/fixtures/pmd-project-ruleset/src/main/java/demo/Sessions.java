package demo;

final class Sessions {
    private static final ThreadLocal<String> CURRENT = new ThreadLocal<>();

    private Sessions() {
    }

    static void open(final String user) {
        CURRENT.set(user);
    }
}
