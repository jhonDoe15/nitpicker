package a;

/** Closed <b>text</b>, <br> single, <br/> whole, a < b and a<b. <T> unknown. */
class Html<T> {
    /** Open <b>text. */
    int open;

    /** Extra </b>, </p>. */
    int extra;

    /** Nested <ul><li><i>text</ul> and more. */
    int nested;

    /** Same <b><b><i><B>. <b> */
    int same;

    /** Other case <TABLE></table>. */
    int otherCase;

    /** A quoted <a href="x>y">z</a>. */
    int quoted;

    /**
     * Over lines <a
     *   href="x">z.
     */
    int lines;

    /** Hidden <!-- <b> --> and <!--> <i>x</i>. */
    int hidden;

    /** Hidden to the end <!-- <b>. */
    int unended;

    /**
     * Not ended <b>.
     * <i
     * and more.
     */
    int cut;

    /** The first sixty characters <b> of the line are shown in the message, not é or all of the others. */
    int long60;

    /** Split <b> 45678901234567890123456789012345678901234567890123456😀 characters. */
    int split;

    /**
     * Ends <
     * with > a line, and </ b>. </>
     */
    int odd;

    /** A type <E> parameter <b>. */
    <E, b> void parameters() {}
}
