package p;

import edu.umd.cs.findbugs.annotations.SuppressFBWarnings;
import edu.umd.cs.findbugs.annotations.SuppressMatchType;

@SuppressFBWarnings(value = "HSM", matchType = SuppressMatchType.EXACT)
public class ExactAbbreviation extends Base {
    public static void s() {}
}
