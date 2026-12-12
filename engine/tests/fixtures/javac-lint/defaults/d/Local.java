package d;
public class Local {
    void local() {
        /** @deprecated */
        class L {}
        /** @deprecated */
        int z = 0;
        Runnable r = new Runnable() {
            /** @deprecated */ public void run() {}
        };
    }
    /** @deprecated */
    @Deprecated(forRemoval = false)
    void x() {}
    /** @deprecated */
    @java.lang.Deprecated
    void y() {}
    /**
     * Text.
     *
     *   @deprecated indented
     */
    void w() {}
    /** * @deprecated star */
    void v() {}
    /**
     @deprecated no star */
    void u() {}
    /** @deprecatedX */
    void t() {}
}
