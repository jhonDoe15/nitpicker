package p;

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings;
import edu.umd.cs.findbugs.annotations.SuppressMatchType;

@SuppressFBWarnings(value = "C.RRECTNESS", matchType = SuppressMatchType.REGEX)
public class RegexCategory extends Base {
    public static void s() {}
}
