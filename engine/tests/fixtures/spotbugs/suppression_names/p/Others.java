package p;

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings;
import edu.umd.cs.findbugs.annotations.SuppressMatchType;

public class Others {
    @SuppressFBWarnings("dm")
    public Boolean abbreviated() {
        return new Boolean(true);
    }

    @SuppressFBWarnings("Bx")
    public Boolean otherAbbreviation() {
        return new Boolean(true);
    }

    @SuppressFBWarnings("performance")
    public Boolean category() {
        return new Boolean(true);
    }
}
