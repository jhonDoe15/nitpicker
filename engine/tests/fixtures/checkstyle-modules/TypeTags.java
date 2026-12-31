package a;

import java.util.Map;

/**
 * The tags of a type.
 *
 * @author
 * @version 1
 * @param <T> known
 * @param <Q	x> not known
 * @param < T > known, but not as a description
 * @param
 * @param q not known
 * @custom not known
 * @since 1
 * @see Map
 * @x.y no tag
 *@noBlank after the asterisk
 ** @twoAsterisks before it
 * text @inside no tag
 * * @afterText no tag
 */
public class TypeTags<T, U extends Map<T, U>> {
    /** @first on the first line */
    protected class First {}

    /**
     * {@code
     * @inCode not reported
     * @param inCode reported
     * }
     * @afterCode reported
     */
    class InCode {}

    /**
     * } {@literal unbalanced
     * @one not reported
     * }
     * @two not reported either
     */
    private class Unbalanced {}

    /**
     * {@link TypeTags {
     * @inLink reported
     * }}
     */
    interface InLink {}

    /**
     * Components.
     *
     * @param a described
     * @param b	after a tab
     * @param e. not known
     * @param <T described
     */
    record Components<T>(int a, String b, int... c) {}

    /** Skipped. @foo */
    @Generated
    enum Skipped {}

    /**
     * @foo not skipped
     */
    @a.Generated
    enum NotSkipped {}

    void local() {
        /** @foo in a method */
        class Local<L> {}
    }

    Object anonymous = new Object() {
        /** @foo in an anonymous class */
        class Inner {}
    };
}

/** @version none */
interface Outer {
    /** @foo public */
    class Member {}

    default void method() {
        /** @foo in a method of an interface */
        class Local {}
    }
}
