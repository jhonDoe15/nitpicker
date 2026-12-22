package p;

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings;
import edu.umd.cs.findbugs.annotations.SuppressMatchType;

@SuppressFBWarnings(value = "HSM.*+METHOD", matchType = SuppressMatchType.REGEX)
public class RegexPossessive extends Base {
    public static void s() {}
}
