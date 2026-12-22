package p;

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings;
import edu.umd.cs.findbugs.annotations.SuppressMatchType;

public class Locals {
    void first() {
        @SuppressFBWarnings
        class Loc {
            void store(String text) {
                int length = text.length();
                System.out.println(text);
            }
        }
        class Loc2 {
            void store(String text) {
                int length = text.length();
                System.out.println(text);
            }
        }
    }

    void second() {
        class Loc {
            void store(String text) {
                int length = text.length();
                System.out.println(text);
            }
        }
    }
}
