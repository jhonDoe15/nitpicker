package p;

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings;
import edu.umd.cs.findbugs.annotations.SuppressMatchType;

@SuppressFBWarnings(value = "HSM_(?=H).*", matchType = SuppressMatchType.REGEX)
public class RegexAhead extends Base {
    public static void s() {}
}
