package walks;

import java.util.List;

/**
 * A literal that rules out the lookup on its own branch while the other branch reaches a lookup two calls further
 * down: every loop of {@code stampEach} still looks a branch up per item.
 */
public class Relay {
    private final BranchRepository branches;

    public Relay(BranchRepository branches) {
        this.branches = branches;
    }

    public void stampEach(List<Branch> all) {
        for (Branch branch : all) {
            stamp(branch);
        }
    }

    public void stamp(Branch branch) {
        route(branch, false);
    }

    private void route(Branch branch, boolean skip) {
        if (skip) {
            branches.findById(branch.id);
            return;
        }
        pass(branch);
    }

    private void pass(Branch branch) {
        fetch(branch);
    }

    private void fetch(Branch branch) {
        branches.findById(branch.id);
    }
}
