package p;

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings;
import edu.umd.cs.findbugs.annotations.SuppressMatchType;

@SuppressFBWarnings(matchType = SuppressMatchType.EXACT)
public class ExactNone extends Base {
    public static void s() {}
}
