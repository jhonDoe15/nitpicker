package use;

import lib.Tag;

class TagUse {
    @Tag(old = "a")
    void tagged() {}
    @Tag(now = "b")
    void tagged2() {}
}
