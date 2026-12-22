package p;

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings;
import edu.umd.cs.findbugs.annotations.SuppressMatchType;

@SuppressFBWarnings(value = "h.m", matchType = SuppressMatchType.REGEX)
public class RegexCase extends Base {
    public static void s() {}
}
