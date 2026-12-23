package p;

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings;
import edu.umd.cs.findbugs.annotations.SuppressMatchType;

public class Classes {
    @SuppressFBWarnings
    public static class Z extends Base {
        public static String shared = "s";
        public final int size = 3;
        private int unread;

        public static void s() {}

        static String read() {
            return shared;
        }

        public void store(String text) {
            unread = 1;
            int length = text.length();
        }
    }

    public static class Z2 extends Base {
        public static String shared = "s";
        public final int size = 3;
        private int unread;

        public static void s() {}

        static String read() {
            return shared;
        }

        public void store(String text) {
            unread = 1;
            int length = text.length();
        }
    }

    public static class Zed extends Base {
        public static String shared = "s";
        public final int size = 3;
        private int unread;

        public static void s() {}

        static String read() {
            return shared;
        }

        public void store(String text) {
            unread = 1;
            int length = text.length();
        }
    }

    public static class Y extends Base {
        public static String shared = "s";
        public final int size = 3;
        private int unread;

        public static void s() {}

        static String read() {
            return shared;
        }

        public void store(String text) {
            unread = 1;
            int length = text.length();
        }
    }
}
