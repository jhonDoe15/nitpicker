package p;

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings;
import edu.umd.cs.findbugs.annotations.SuppressMatchType;

@SuppressFBWarnings(value = "HSM_HIDING_METHOD", matchType = SuppressMatchType.EXACT)
public class ExactName extends Base {
    public static void s() {}
}
