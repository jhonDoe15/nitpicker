package p;

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings;
import edu.umd.cs.findbugs.annotations.SuppressMatchType;

@SuppressFBWarnings(value = "hsm", matchType = SuppressMatchType.EXACT)
public class ExactCase extends Base {
    public static void s() {}
}
