package p;

import edu.umd.cs.findbugs.annotations.CheckForNull;
import edu.umd.cs.findbugs.annotations.Nullable;
import java.util.function.Function;
import javax.annotation.Nonnull;
import javax.annotation.meta.When;

public class Marked {
    volatile boolean flag;

    int multiLine(@CheckForNull String s) {
        int base = 1;
        int more = base + 2;
        return more + s.length();
    }

    int two(@CheckForNull String a, @CheckForNull String b) {
        return a.length() + b.length();
    }

    int oneOfTwo(@CheckForNull String a, String b) {
        return a.length() + b.length();
    }

    Marked(@CheckForNull String s) {
        int n = s.length();
        flag = n > 0;
    }

    Function<String, Integer> lambda() {
        return (@CheckForNull String s) -> s.length();
    }

    int spotNullable(@Nullable String s) {
        return s.length();
    }

    int javaxNullable(@javax.annotation.Nullable String s) {
        return s.length();
    }

    int javaxCheckForNull(@javax.annotation.CheckForNull String s) {
        return s.length();
    }

    int maybe(@Nonnull(when = When.MAYBE) String s) {
        return s.length();
    }

    int nickname(@p.Nullable String s) {
        return s.length();
    }

    int tested(@CheckForNull String s) {
        if (s != null) {
            return s.length();
        }
        return 0;
    }

    int branch(@CheckForNull String s) {
        if (flag) {
            return 0;
        }
        return s.length();
    }

    int reassigned(@CheckForNull String s) {
        s = "x";
        return s.length();
    }

    int onlyLock(@CheckForNull Object y) {
        synchronized (y) {
        }
        return 0;
    }

    int inTry(@CheckForNull String s) {
        try {
            return s.length();
        } catch (RuntimeException e) {
            return -1;
        }
    }

    int viaTryFinally(@CheckForNull String s) {
        try {
            flag = true;
        } finally {
            flag = false;
        }
        return s.length();
    }

    int inFinally(@CheckForNull String s) {
        try {
            flag = true;
        } finally {
            flag = s.isEmpty();
        }
        return 0;
    }

    int inSynchronized(@CheckForNull String s) {
        synchronized (this) {
            flag = s.isEmpty();
        }
        return 0;
    }

    int caughtThrowable(@CheckForNull String s) {
        try {
            flag = s.isEmpty();
        } catch (Throwable t) {
            return 1;
        }
        return 0;
    }

    static class Base {
        int size(@CheckForNull String s) {
            return s.length();
        }
    }

    static class Sub extends Base {
        @Override
        int size(String s) {
            return s.length();
        }
    }

    static class MediumBase {
        int size(@Nullable String s) {
            return s.length();
        }
    }

    static class MediumSub extends MediumBase {
        @Override
        int size(String s) {
            return s.length();
        }
    }

    static class ViaInterface implements Shape {
        public int area(String s) {
            return s.length();
        }
    }

    interface Shape {
        int area(@CheckForNull String s);
    }

    abstract static class Abs {
        abstract int area(@CheckForNull String s);
    }
}
