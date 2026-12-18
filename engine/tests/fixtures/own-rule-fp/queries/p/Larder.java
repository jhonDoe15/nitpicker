package p;

import jakarta.persistence.EntityManager;
import jakarta.persistence.TypedQuery;
import jakarta.persistence.criteria.CriteriaBuilder;
import jakarta.persistence.criteria.CriteriaQuery;
import jakarta.persistence.criteria.Root;
import java.util.List;

public class Larder {
    private final EntityManager em;

    Larder(EntityManager em) {
        this.em = em;
    }

    boolean exists(long owner, String code) {
        CriteriaBuilder cb = em.getCriteriaBuilder();
        CriteriaQuery<Long> criteria = cb.createQuery(Long.class);
        Root<Shelf> root = criteria.from(Shelf.class);
        criteria.where(cb.equal(root.get("code"), code));
        TypedQuery<Long> query = em.createQuery(criteria);
        query.setMaxResults(1);
        List<Long> found = query.getResultList();
        return !found.isEmpty();
    }

    Shelf shelfByPair(long owner, long id) {
        List<Shelf> rows = em.createQuery("select s from Shelf s where s.owner.id = :owner and s.id = :id", Shelf.class)
                .setParameter("owner", owner).setParameter("id", id).setMaxResults(1).getResultList();
        return rows.isEmpty() ? null : rows.get(0);
    }

    Shelf single(long owner, String label) {
        List<Shelf> two = em.createQuery("select s from Shelf s where s.owner.id = :owner and s.label = :label", Shelf.class)
                .setParameter("owner", owner).setParameter("label", label).setMaxResults(2).getResultList();
        if (two.size() > 1) {
            throw new IllegalStateException("twofold");
        }
        return two.isEmpty() ? null : two.get(0);
    }

    int countUpTo(long owner, int limit) {
        return em.createNativeQuery("select id from shelf where holder_no = :owner limit :limit for update")
                .setParameter("owner", owner).setParameter("limit", limit).getResultList().size();
    }

    Shelf firstOfOwner(long owner) {
        List<Shelf> rows = em.createQuery("select s from Shelf s where s.owner.id = :owner", Shelf.class)
                .setParameter("owner", owner).setMaxResults(1).getResultList();
        return rows.isEmpty() ? null : rows.get(0);
    }

    Shelf firstOfJoinedKey(long owner) {
        List<Shelf> rows = em.createQuery("select s from Shelf s join s.owner o where o.id = :owner", Shelf.class)
                .setParameter("owner", owner).setMaxResults(1).getResultList();
        return rows.isEmpty() ? null : rows.get(0);
    }

    Shelf firstOfTwo(long owner) {
        List<Shelf> two = em.createQuery("select s from Shelf s where s.owner.id = :owner", Shelf.class)
                .setParameter("owner", owner).setMaxResults(2).getResultList();
        return two.isEmpty() ? null : two.get(0);
    }

    List<Shelf> page(int offset, int size) {
        CriteriaBuilder cb = em.getCriteriaBuilder();
        CriteriaQuery<Shelf> criteria = cb.createQuery(Shelf.class);
        criteria.from(Shelf.class);
        return em.createQuery(criteria).setFirstResult(offset).setMaxResults(size).getResultList();
    }

    boolean pageIsEmpty(long id, int offset) {
        return em.createQuery("select s from Shelf s where s.id = :id", Shelf.class)
                .setParameter("id", id).setFirstResult(offset).setMaxResults(1).getResultList().isEmpty();
    }

    Jar itemOfShelf(long id) {
        List<Jar> rows = em.createQuery("select i from Shelf s join s.items i where s.id = :id", Jar.class)
                .setParameter("id", id).setMaxResults(1).getResultList();
        return rows.isEmpty() ? null : rows.get(0);
    }

    Shelf keyOrLabel(long id, String label) {
        List<Shelf> rows = em.createQuery("select s from Shelf s where s.id = :id or s.label = :label", Shelf.class)
                .setParameter("id", id).setParameter("label", label).setMaxResults(1).getResultList();
        return rows.isEmpty() ? null : rows.get(0);
    }

    Shelf firstOfTwoLoosely(long owner) {
        List<Shelf> two = em.createQuery("select s from Shelf s where s.owner.id = :owner", Shelf.class)
                .setParameter("owner", owner).setMaxResults(2).getResultList();
        if (two.size() > 5) {
            throw new IllegalStateException("nohow");
        }
        return two.isEmpty() ? null : two.get(0);
    }

    Shelf probeThenSingle(long owner) {
        TypedQuery<Shelf> query = em.createQuery("select s from Shelf s where s.owner.id = :owner", Shelf.class);
        query.setParameter("owner", owner);
        query.setMaxResults(1);
        if (query.getResultList().isEmpty()) {
            return null;
        }
        return query.getSingleResult();
    }

    boolean anyFailed(long owner) {
        return em.createQuery("select s from Shelf s where s.owner.id = :owner", Shelf.class)
                .setParameter("owner", owner).setMaxResults(1).getResultList().stream().anyMatch(s -> s.failed);
    }

    boolean anyFailedRow(long owner) {
        return em.createNativeQuery("select failed from shelf where holder_no = :owner limit 50")
                .setParameter("owner", owner).getResultList().stream().anyMatch(Boolean.TRUE::equals);
    }

    Shelf warnOnTwo(long owner) {
        List<Shelf> two = em.createQuery("select s from Shelf s where s.owner.id = :owner", Shelf.class)
                .setParameter("owner", owner).setMaxResults(2).getResultList();
        if (two.size() > 1) {
            System.err.println("manyfold");
        }
        return two.isEmpty() ? null : two.get(0);
    }

    Shelf strictlyOne(long owner, boolean strict) {
        List<Shelf> two = em.createQuery("select s from Shelf s where s.owner.id = :owner", Shelf.class)
                .setParameter("owner", owner).setMaxResults(2).getResultList();
        if (strict) {
            if (two.size() > 1) {
                throw new IllegalStateException("twofold");
            }
        }
        return two.isEmpty() ? null : two.get(0);
    }

    int nestedLimit() {
        return em.createNativeQuery("select s.id from shelf s join (select id from aisle limit 10) a on s.aisle_id = a.id")
                .getResultList().size();
    }

    boolean firstPresent(long owner) {
        return em.createQuery("select s from Shelf s where s.owner.id = :owner", Shelf.class)
                .setParameter("owner", owner).setMaxResults(1).getResultList().stream().findFirst().isPresent();
    }

    boolean anyPresent(long owner) {
        return em.createQuery("select s from Shelf s where s.owner.id = :owner", Shelf.class)
                .setParameter("owner", owner).setMaxResults(1).getResultList().stream().findAny().isPresent();
    }

    Shelf firstOrNothing(long owner) {
        return em.createQuery("select s from Shelf s where s.owner.id = :owner", Shelf.class)
                .setParameter("owner", owner).setMaxResults(1).getResultList().stream().findFirst().orElse(null);
    }

    long counted(long owner) {
        return em.createQuery("select s from Shelf s where s.owner.id = :owner", Shelf.class)
                .setParameter("owner", owner).setMaxResults(2).getResultList().stream().count();
    }

    static class Jar {
    }

    static class Shelf {
        boolean failed;
    }
}
