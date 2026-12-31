package a;

/** @foo above blank lines */

// and a line comment
/* and a comment
 * of its own */
class Placed {
    /** @foo on the line of the type */ class SameLine {}

    /** @foo before code */ int field;
    class AfterCode {}

    /** @foo hidden by code */
    int other;
    class AfterField {}

    int before; /** @foo after code */
    class AfterDoc {}

    /** @foo above an annotation */
    @Deprecated
    // and a line comment
    class Annotated {}

    @Deprecated
    /** @foo below an annotation */
    class Below {}

    /**/
    class Empty {}

    /***/
    class Stars {}

    /** @foo hidden by a comment beside code */
    int beside; /* a */
    class Beside {}
}
