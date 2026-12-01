package p;

public class Dead {
    int field;
    int other;

    void fieldOverwritten(int k) {
        switch (k) {
            case 1:
                field = 1;
            case 2:
                field = 2;
                break;
            default:
                break;
        }
    }

    int localOverwritten(int k) {
        int local = 0;
        switch (k) {
            case 1:
                local = 1;
            case 2:
                local = 2;
                break;
            default:
                break;
        }
        return local;
    }

    void readFirst(int k) {
        switch (k) {
            case 1:
                field = 1;
            case 2:
                other = field + 1;
                field = 2;
                break;
            default:
                break;
        }
    }

    void intoThrow(int k) {
        switch (k) {
            case 1:
                field = 1;
            case 2:
                throw new IllegalStateException();
            default:
                break;
        }
    }

    int localIntoThrow(int k) {
        int local = 0;
        switch (k) {
            case 1:
                local = 1;
            case 2:
                throw new IllegalStateException();
            default:
                break;
        }
        return local;
    }

    void compound(int k) {
        switch (k) {
            case 1:
                field = 1;
            case 2:
                field += 2;
                break;
            default:
                break;
        }
    }

    void storeThenBreak(int k) {
        switch (k) {
            case 1:
                field = 1;
                break;
            case 2:
                field = 2;
                break;
            default:
                break;
        }
    }

    int localCompound(int k) {
        int local = 0;
        switch (k) {
            case 1:
                local = 1;
            case 2:
                local += 2;
                break;
            default:
                break;
        }
        return local;
    }

    int localReadFirst(int k) {
        int local = 0;
        int next = 0;
        switch (k) {
            case 1:
                local = 1;
            case 2:
                next = local;
                local = 2;
                break;
            default:
                break;
        }
        return local + next;
    }

    void twoStores(int k) {
        int a = 0;
        int b = 0;
        switch (k) {
            case 1:
                a = 1;
                b = 1;
            case 2:
                a = 2;
                b = 2;
                break;
            default:
                break;
        }
        System.out.println(a + b);
    }

    void threeCases(int k) {
        int a = 0;
        switch (k) {
            case 1:
                a = 1;
            case 2:
                System.out.println("two");
            case 3:
                a = 3;
                break;
            default:
                break;
        }
        System.out.println(a);
    }

    void fieldIntoThrowWithOther(int k) {
        int local = 0;
        switch (k) {
            case 1:
                local = 1;
            case 2:
                field = 3;
                throw new IllegalStateException();
            default:
                break;
        }
        System.out.println(local);
    }

    static class Inner {
        int member;

        void nested(int k) {
            switch (k) {
                case 1:
                    member = 1;
                case 2:
                    member = 2;
                    break;
                default:
                    break;
            }
        }
    }
}
