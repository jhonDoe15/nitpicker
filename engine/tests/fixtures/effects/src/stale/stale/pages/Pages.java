package stale.pages;

import org.springframework.data.repository.CrudRepositoryExtensionsKt;
import org.springframework.transaction.annotation.Transactional;

@Transactional
public class Pages {
    private final PageRepository pages;
    private final PageBean bean;

    public Pages(PageRepository pages, PageBean bean) {
        this.pages = pages;
        this.bean = bean;
    }

    public Page defaultFinder(Long id, String title) {
        pages.need(id);
        pages.rename(id, title);
        return pages.need(id);
    }

    public Page nullable(Long id, String title) {
        if (CrudRepositoryExtensionsKt.findByIdOrNull(pages, id) == null) {
            return null;
        }
        pages.renameRow(id, title);
        return CrudRepositoryExtensionsKt.findByIdOrNull(pages, id);
    }

    public Page present(Long id, String title) {
        if (pages.findById(id).isEmpty()) {
            throw new IllegalStateException();
        }
        pages.rename(id, title);
        return pages.need(id);
    }

    public String secondField(Long id, String title, String text) {
        pages.need(id).setTitle(title);
        pages.rewrite(id, title, text);
        return pages.need(id).getText();
    }

    public void writtenBack(Long id, String title, String owner) {
        pages.need(id);
        pages.rename(id, title);
        pages.need(id).setOwner(owner);
    }

    public Page separateBean(Long id, String title) {
        pages.need(id);
        bean.renameApart(id, title);
        return pages.need(id);
    }

    public PageCard card(Long id, String title) {
        pages.need(id);
        pages.rename(id, title);
        return PageCard.of(pages.need(id));
    }

    public Page switched(Long id, int kind) {
        pages.need(id);
        switch (kind) {
            case 1 -> pages.rename(id, "first");
            case 2 -> pages.rename(id, "second");
            default -> throw new IllegalArgumentException();
        }
        return pages.need(id);
    }
}
