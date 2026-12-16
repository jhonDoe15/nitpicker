package walks;

import java.util.List;
import java.util.Map;

/** A loop that takes the next entry from the value of the one before: the walk ends and the lookup is reported. */
public class Chain {
    private final BranchRepository branches;

    public Chain(BranchRepository branches) {
        this.branches = branches;
    }

    @SuppressWarnings("unchecked")
    public void drainEach(Map.Entry<Object, Object> entry) {
        while (entry != null) {
            branches.findByIdIn((List<Long>) entry.getKey());
            entry = (Map.Entry<Object, Object>) entry.getValue();
        }
    }
}
