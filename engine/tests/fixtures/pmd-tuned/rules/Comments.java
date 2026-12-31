/* licence
 * second line of a header that is rather long, longer than twenty and longer than eighty characters in total.
 */
/// Package doc in markdown

package p;

import java.io.ObjectStreamField;
import java.io.Serializable;

/**
 * Doc.
 */
// between
@SuppressWarnings("PMD.CommentSize")
public class Comments implements Serializable {
    /** doc */
    private static final long serialVersionUID = 1L;
    private static final ObjectStreamField[] serialPersistentFields = {};
    static final Long serialVersionUID2 = 1L;

    /**/
    int a; /// tail one
    /// joined to the tail one
    int b; //TODO x
    // idiot The bar
    /*/ odd start
     jerk
     */
    int c;

    /**
     *
     * one
     *
     */ /* default */
    int d;

    /** a very long line of documentation that is certainly longer than eighty characters */ int e;

    /// markdown one
    /// markdown two

    /// markdown three
    void f() {
        // inside f with a long comment that goes over the limit of eighty characters for sure, yes
        int x = 0; /* idiot */
    }

    /* default */ Comments() {
    }

    /** Doc. */ /* package */
    Comments(int a) {
    }

    Comments(long a) {
        /* default */
        this.a = 1;
    }

    /** Doc. */
    Comments(short a) {
        /* default */
    }

    final /* default */ int g = 1;
    final int /* default */ h = 1;
    static /* default */ class Inner {
    }

    static class Inner2 /* default */ {
    }

    static class Inner3 {
        /* default */ int x;
    }

    class Inner4 {
        /* default */ int x;
    }

    /*default*/ interface Nested {
        int F = 1;

        void m();
    }

    interface Nested2 {
    }

    @Deprecated /* default */ enum E {
        /** Doc. */ A,
        B;

        E() {
        }

        /* default*/ void n() {
        }
    }

    enum E2 {
        A
    }

    @interface An {
        int value() default 1;
    }

    record Rec(int a) {
        Rec {
        }

        void q() {
        }
    }

    /** Doc. */
    public int getA() {
        return a;
    }

    public int getB() {
        return b;
    }

    public void setB(int b) {
        this.b = b;
    }

    /** Doc. */
    @Override
    public String toString() {
        return "";
    }

    @Override
    public int hashCode() {
        return 1;
    }

    /** Doc. */
    @Deprecated
    // later
    protected void prot() {
    }

    protected void prot2() {
    }

    public void pub() {
        class Local {
            int z;
        }
        Object o = new Object() {
            int w;

            void u() {
            }
        };
    }
}

class Top {
}

/* default */ enum TopEnum {
}

interface TopInterface {
}

@interface TopAnnotation {
}

record TopRecord() {
}
/* idiot at the end */
