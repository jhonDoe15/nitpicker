package n;

class SameBranches {
    Object field(boolean f, Branches.Sub<String> sub, Branches.Box<String> text) {
        return (String) (f ? sub : text).v;
    }
}
