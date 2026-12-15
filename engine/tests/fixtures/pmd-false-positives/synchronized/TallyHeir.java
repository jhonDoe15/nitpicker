public class TallyHeir extends Base {
    synchronized void heirBump() { // R
        this.parentLevel++;
    }

    void nudgeParent() {
        synchronized (this) { // R
            super.parentLevel++;
        }
    }
}
