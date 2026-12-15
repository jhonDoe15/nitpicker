package p;

import jakarta.persistence.EntityManager;
import jakarta.persistence.TypedQuery;
import java.util.List;
import java.util.Set;

// Shapes whose in list stays reported after review: negations the text check must see, and caller caps
// that only control flow could prove.
public class Crates {
    enum Glaze {
        MATTE, GLOSS
    }

    private static final int PAGE = 400;
    private static final int UNCHECKED_PAGE = 90_000;

    private final EntityManager em;

    Crates(EntityManager em) {
        this.em = em;
    }

    List<Crate> tackedOn(Set<Glaze> skip, boolean filter) {
        String jpql = "select c from Crate c where c.heft > 0";
        if (filter) {
            jpql += " and c.glaze not in :skip";
        }
        TypedQuery<Crate> q = em.createQuery(jpql, Crate.class);
        q.setParameter("skip", skip);
        return q.getResultList();
    }

    List<Long> bracketed(Set<Glaze> skip) {
        return em.createQuery("select c.id from Crate c where not (c.glaze in :skip)", Long.class)
                .setParameter("skip", skip).getResultList();
    }

    List<Long> flipFlop(Set<Glaze> glazes, boolean invert) {
        String q = "select c.id from Crate c where c.glaze in :glazes";
        if (invert) {
            q = "select c.id from Crate c where c.glaze not in :glazes";
        }
        return em.createQuery(q, Long.class).setParameter("glazes", glazes).getResultList();
    }

    void onAWhim(List<Long> ids, boolean strict) {
        if (strict) {
            if (ids.size() > 100) {
                throw new IllegalArgumentException("at most 100");
            }
        }
        inkPress(ids);
    }

    void negated(List<Long> ids) {
        if (!(ids.size() > 100)) {
            throw new IllegalArgumentException("more than 100");
        }
        inkPress(ids);
    }

    void grown(List<Long> ids, List<Long> more) {
        if (ids.size() > 100) {
            throw new IllegalArgumentException("at most 100");
        }
        ids.addAll(more);
        inkPress(ids);
    }

    void roomy(List<Long> ids) {
        if (ids.size() > 100000) {
            throw new IllegalArgumentException("too many");
        }
        inkPress(ids);
    }

    private void inkPress(List<Long> ids) {
        em.createQuery("update Crate c set c.inked = true where c.id in :ids").setParameter("ids", ids).executeUpdate();
    }

    void checkedThenWidened(List<Long> ids) {
        if (ids.size() > 100) {
            throw new IllegalArgumentException("at most 100");
        }
        bloat(ids);
    }

    private void bloat(List<Long> ids) {
        ids = List.copyOf(ids);
        em.createQuery("update Crate c set c.bloated = true where c.id in :ids").setParameter("ids", ids).executeUpdate();
    }

    List<Long> endless() {
        List<Crate> page = em.createQuery("select c from Crate c order by c.id", Crate.class)
                .setMaxResults(Integer.MAX_VALUE).getResultList();
        List<Long> ids = page.stream().map(Crate::id).toList();
        return em.createQuery("select l.id from Sticker l where l.crate.id in :ids", Long.class)
                .setParameter("ids", ids).getResultList();
    }

    List<Long> gargantuan() {
        List<Crate> page = em.createQuery("select c from Crate c order by c.id", Crate.class)
                .setMaxResults(UNCHECKED_PAGE).getResultList();
        List<Long> ids = page.stream().map(Crate::id).toList();
        return em.createQuery("select l.id from Sticker l where l.crate.id in :ids", Long.class)
                .setParameter("ids", ids).getResultList();
    }

    List<Long> literalPage() {
        List<Crate> page = em.createQuery("select c from Crate c order by c.id", Crate.class)
                .setMaxResults(250).getResultList();
        List<Long> ids = page.stream().map(Crate::id).toList();
        return em.createQuery("select l.id from Sticker l where l.crate.id in :ids", Long.class)
                .setParameter("ids", ids).getResultList();
    }

    List<Long> constantPage() {
        List<Crate> page = em.createQuery("select c from Crate c order by c.id", Crate.class)
                .setMaxResults(PAGE).getResultList();
        List<Long> ids = page.stream().map(Crate::id).toList();
        return em.createQuery("select l.id from Sticker l where l.crate.id in :ids", Long.class)
                .setParameter("ids", ids).getResultList();
    }

    List<Long> heldText(Set<Glaze> glazes) {
        String q = "select c.id from Crate c where c.glaze in :glazes";
        return em.createQuery(q, Long.class).setParameter("glazes", glazes).getResultList();
    }

    record Crate(Long id) {
    }
}
