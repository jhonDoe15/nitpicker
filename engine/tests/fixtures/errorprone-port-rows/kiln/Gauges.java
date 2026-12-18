package kiln;

public class Gauges {
    static class Dial {
        Integer reading;

        Integer readingIfSet() {
            return null;
        }
    }

    static Integer choose(boolean fixed, boolean live, Dial dial) {
        Integer value = fixed ? dial.reading : live ? dial.readingIfSet() : null;
        return value;
    }

    static Integer start() {
        return 1;
    }

    static Integer cap(boolean auto, boolean sync, double size) {
        return auto ? start() : (sync ? (int) size : null);
    }

    static int capUnboxed(boolean auto, boolean sync, double size) {
        return auto ? start() : (sync ? (int) size : null);
    }

    static int mixed(boolean auto, boolean sync, double size) {
        int width = auto ? 1 : (sync ? (int) size : null);
        return width;
    }

    static int direct(boolean sync, double size) {
        int width = sync ? (int) size : null;
        return width;
    }

    static Integer plain(boolean sync, double size) {
        return sync ? (int) size : null;
    }
}
