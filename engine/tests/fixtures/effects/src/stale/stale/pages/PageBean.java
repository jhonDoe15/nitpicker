package stale.pages;

import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;

public class PageBean {
    private final PageRepository pages;

    public PageBean(PageRepository pages) {
        this.pages = pages;
    }

    @Transactional(propagation = Propagation.REQUIRES_NEW)
    public void renameApart(Long id, String title) {
        pages.renameAndClear(id, title);
    }

    @InNewTransaction
    public Page readApart(Long id) {
        return pages.findById(id).orElseThrow();
    }
}
