package p;

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings;
import edu.umd.cs.findbugs.annotations.SuppressMatchType;

@SuppressFBWarnings(value = "", matchType = SuppressMatchType.EXACT)
public class ExactEmpty extends Base {
    public static void s() {}
}
