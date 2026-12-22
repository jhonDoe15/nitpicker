package p;

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings;
import edu.umd.cs.findbugs.annotations.SuppressMatchType;

public class Comparators {
    static class C implements java.util.Comparator<String> {
        public int compare(String left, String right) {
            return 0;
        }

        @SuppressFBWarnings
        public void waived() {}
    }

    static class C2 implements java.util.Comparator<String> {
        public int compare(String left, String right) {
            return 0;
        }
    }

    static class D implements java.util.Comparator<String> {
        public int compare(String left, String right) {
            return 0;
        }
    }
}
