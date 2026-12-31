/* A header
that is kept. */
package sample.shapes; // trailing

/**
 * Describes things. With a <b>paragraph</b> that is much longer than one line may be, so that it is
 * filled again by the formatter.
 *
 * <p>Another paragraph.
 *
 * <ul>
 *   <li>one
 *   <li>two that is long enough to be broken when it is written with the indentation of a list item
 *       here
 * </ul>
 *
 * <pre>
 *   kept   as it is
 * </pre>
 *
 * {@code some code here} and {@link java.util.List a list}
 *
 * @param <T> a type continued
 * @return nothing
 * @throws Exception when something goes wrong and the description of it takes more than one line to
 *     be told
 */
class Comments<T> {
    /** Short. */
    int a;

    /** Fits in one line. */
    int b; // behind   the field

    // no space
    int c; /* inline */
    int d;

    void call(/* first= */ int x, /* second= */ int y) {
        call(
                /* x= */ 1,
                /* y= */ 2); // a trailing comment that is so long that it goes far over the end of
                             // the line, so it is broken
        // alone
        /*
        * A block
          with uneven lines
        */
        if (a) {
            // empty but for this
        } else {
            /* nothing */
        }
        call(
                1, // one
                2);
        // last
    }

    /**
     * @return the value
     */
    int e() {
        return 1;
    }
    // at the end
}
// after everything
