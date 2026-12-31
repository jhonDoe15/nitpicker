package a;

/** No end */
public class Sentences {
    /** Ends. */
    public int ended;

    /** Ends in v1.2 only */
    public int number;

    /** Ends before a tag.<br> And goes on */
    public int beforeTag;

    /**
     * Goes on
     *
     * and ends here!
     * @since 1
     */
    protected int later;

    /** {@return the answer} */
    int inline() {
        return 1;
    }

    /** The answer. {@return the answer} */
    int inlineLate() {
        return 1;
    }

    /** {@return the
     * answer} */
    int inlineOnTwoLines() {
        return 1;
    }

    /** {@inheritDoc} */
    public String toString() {
        return "";
    }

    /** {@inheritDoc} */
    static void inheritsNothing() {}

    /** {@inheritDoc} */
    int inheritsNoField;

    /** */
    int empty;

    /**
     * @see Object
     */
    private int onlyTags;

    /***
     ** Stars **
     **/
    int stars;

    /** A constructor */
    Sentences() {
        /** A local type */
        class Local {}
    }

    /** An enum */
    enum Kind {
        /** A constant */
        ONE,
        /** Two. */
        TWO;

        /** A constructor */
        Kind() {}
    }

    /** A record */
    record Pair(int a) {
        /** A constructor */
        Pair {}
    }

    /** An annotation */
    @interface Mark {
        /** A value */
        int value();
    }

    Object anonymous = new Object() {
        /** Of an anonymous class */
        int field;
    };
}

/** An interface */
interface Holder {
    /** A method */
    void method();

    /** A field */
    int FIELD = 1;
}
