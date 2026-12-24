package stale.pages;

public class PageCard {
    private String title;
    private String owner;

    public static PageCard ofOwner(Page page) {
        PageCard card = new PageCard();
        card.setOwner(page.getOwner());
        return card;
    }

    public static PageCard of(Page page) {
        PageCard card = ofOwner(page);
        card.setTitle(page.getTitle());
        return card;
    }

    public String getTitle() {
        return title;
    }

    public void setTitle(String title) {
        this.title = title;
    }

    public void setOwner(String owner) {
        this.owner = owner;
    }
}
