package stale.pages;

import jakarta.persistence.EntityManager;
import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.transaction.support.TransactionOperations;

@Transactional
public class FinePages {
    private final PageRepository pages;
    private final LineRepository lines;
    private final DraftRepository drafts;
    private final PageBean bean;
    private final EntityManager entities;
    private final TransactionOperations template;

    public FinePages(
            PageRepository pages,
            LineRepository lines,
            DraftRepository drafts,
            PageBean bean,
            EntityManager entities,
            TransactionOperations template) {
        this.pages = pages;
        this.lines = lines;
        this.drafts = drafts;
        this.bean = bean;
        this.entities = entities;
        this.template = template;
    }

    public PageCard cardWithoutIt(Long id, String title) {
        pages.need(id);
        pages.rename(id, title);
        return PageCard.ofOwner(pages.need(id));
    }

    public PageCard cardSetAgain(Long id, String title) {
        pages.need(id);
        pages.rename(id, title);
        PageCard card = PageCard.of(pages.need(id));
        card.setTitle(title);
        return card;
    }

    public String authorTitle(Long id, String title) {
        pages.need(id);
        pages.rename(id, title);
        return pages.need(id).getAuthor().getTitle();
    }

    public Page notFoundBefore(Long id, String title) {
        Page page = pages.findById(id).orElse(null);
        if (page != null) {
            return page;
        }
        pages.rename(id, title);
        return pages.need(id);
    }

    public Page emptyBefore(Long id, String title) {
        if (pages.findById(id).isPresent()) {
            throw new IllegalStateException();
        }
        pages.rename(id, title);
        return pages.need(id);
    }

    public Page clearingDefault(Long id, String title) {
        pages.need(id);
        pages.renameFresh(id, title);
        return pages.need(id);
    }

    public Page clearingCallback(Long id, String title) {
        pages.need(id);
        template.execute(status -> pages.renameAndClear(id, title));
        return pages.need(id);
    }

    public Page clearedInCallback(Long id, String title) {
        pages.need(id);
        template.execute(
                status -> {
                    pages.rename(id, title);
                    entities.clear();
                    return null;
                });
        return pages.need(id);
    }

    public void parentOnly(Long id, Page child, String title) {
        pages.need(id);
        pages.rename(id, title);
        child.setParent(pages.need(id));
    }

    public void deleted(Long id, String title) {
        pages.need(id);
        pages.rename(id, title);
        pages.delete(pages.need(id));
    }

    public Page composedAnnotation(Long id, String title) {
        pages.need(id);
        pages.rename(id, title);
        return bean.readApart(id);
    }

    public Page hinted(Long id, String title) {
        pages.need(id);
        pages.rename(id, title);
        return pages.readAgain(id);
    }

    public Page cachedFirst(Long id, String title) {
        pages.cached(id);
        pages.rename(id, title);
        return pages.need(id);
    }

    public Page finderApart(Long id, String title) {
        pages.need(id);
        pages.rename(id, title);
        return pages.apart(id);
    }

    public int anotherLine(Long order, Long product, Long other) {
        lines.line(order, product);
        lines.count(order, other, 3);
        return lines.line(order, product).getAmount();
    }

    public void onlyChangedColumns(Long id, String title, String owner) {
        drafts.findById(id).orElseThrow();
        drafts.rename(id, title);
        drafts.findById(id).orElseThrow().setOwner(owner);
    }

    public Page bothSet(Long id, String title) {
        pages.need(id).getOwner();
        pages.need(id).setTitle(title);
        pages.rename(id, title);
        return pages.need(id);
    }

    @Transactional(propagation = Propagation.SUPPORTS)
    public Page maybeNoTransaction(Long id, String title) {
        pages.need(id);
        pages.rename(id, title);
        return pages.need(id);
    }
}
