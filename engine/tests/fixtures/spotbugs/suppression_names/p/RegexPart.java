package p;

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings;
import edu.umd.cs.findbugs.annotations.SuppressMatchType;

@SuppressFBWarnings(value = "HIDING", matchType = SuppressMatchType.REGEX)
public class RegexPart extends Base {
    public static void s() {}
}
