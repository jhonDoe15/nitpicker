package walks;

import java.util.List;

/**
 * A walk four private steps deep where each step passes its literal flag on to 8 calls of the next one and looks a
 * branch up only when the flag is set: a loop that passes {@code false} does no I/O per item, one that passes
 * {@code true} or a flag of its own does.
 */
public class Canopy {
    private final BranchRepository branches;

    public Canopy(BranchRepository branches) {
        this.branches = branches;
    }

    public void sweepEach(List<Branch> all) {
        for (Branch branch : all) {
            walk0(branch, false);
        }
    }

    public void auditEach(List<Branch> all) {
        for (Branch branch : all) {
            walk0(branch, true);
        }
    }

    public void checkEach(List<Branch> all, boolean audit) {
        for (Branch branch : all) {
            walk0(branch, audit);
        }
    }

    private void walk0(Branch branch, boolean audit) {
        if (audit) {
            branches.findById(branch.id);
        }
        walk1(branch.left, audit);
        walk1(branch.right, audit);
        walk1(branch.left, audit);
        walk1(branch.right, audit);
        walk1(branch.left, audit);
        walk1(branch.right, audit);
        walk1(branch.left, audit);
        walk1(branch.right, audit);
        mark0(branch);
        mark1(branch);
        mark2(branch);
        mark3(branch);
    }

    private void walk1(Branch branch, boolean audit) {
        if (audit) {
            branches.findById(branch.id);
        }
        walk2(branch.left, audit);
        walk2(branch.right, audit);
        walk2(branch.left, audit);
        walk2(branch.right, audit);
        walk2(branch.left, audit);
        walk2(branch.right, audit);
        walk2(branch.left, audit);
        walk2(branch.right, audit);
        mark0(branch);
        mark1(branch);
        mark2(branch);
        mark3(branch);
    }

    private void walk2(Branch branch, boolean audit) {
        if (audit) {
            branches.findById(branch.id);
        }
        walk3(branch.left, audit);
        walk3(branch.right, audit);
        walk3(branch.left, audit);
        walk3(branch.right, audit);
        walk3(branch.left, audit);
        walk3(branch.right, audit);
        walk3(branch.left, audit);
        walk3(branch.right, audit);
        mark0(branch);
        mark1(branch);
        mark2(branch);
        mark3(branch);
    }

    private void walk3(Branch branch, boolean audit) {
        if (audit) {
            branches.findById(branch.id);
        }
        mark0(branch);
        mark1(branch);
        mark2(branch);
        mark3(branch);
    }

    private static void mark0(Branch branch) {
        branch.marks += 1;
    }

    private static void mark1(Branch branch) {
        branch.marks += 2;
    }

    private static void mark2(Branch branch) {
        branch.marks += 3;
    }

    private static void mark3(Branch branch) {
        branch.marks += 4;
    }
}
