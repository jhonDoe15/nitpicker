package walks;

import java.util.List;

/**
 * A tested parameter that may be set from another one first: the literal passed for the other parameter decides
 * nothing, since the test sees the caller's own value when the swap does not run.
 */
public class Swap {
    private final BranchRepository branches;

    public Swap(BranchRepository branches) {
        this.branches = branches;
    }

    public void testEach(List<Branch> all, Branch hint, boolean swap) {
        for (Branch branch : all) {
            test(branch, hint, null, swap);
        }
    }

    public void passEach(List<Branch> all, Branch hint, boolean swap) {
        for (Branch branch : all) {
            pass(branch, hint, null, swap);
        }
    }

    private void test(Branch branch, Branch hint, Branch other, boolean swap) {
        if (swap) {
            hint = other;
        }
        if (hint != null) {
            branches.findById(branch.id);
        }
    }

    private void pass(Branch branch, Branch hint, Branch other, boolean swap) {
        if (swap) {
            hint = other;
        }
        look(branch, hint);
    }

    private void look(Branch branch, Branch hint) {
        if (hint != null) {
            branches.findById(branch.id);
        }
    }
}
