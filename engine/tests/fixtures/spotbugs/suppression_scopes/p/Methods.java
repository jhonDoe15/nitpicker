package p;

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings;
import edu.umd.cs.findbugs.annotations.SuppressMatchType;

public class Methods {
    static class Z extends Base {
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

        @SuppressFBWarnings
        public void waived() {}
    }

    static class Z2 extends Base {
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

    static class Y extends Base {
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
