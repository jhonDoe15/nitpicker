package p;

import jakarta.persistence.EntityManager;
import java.util.ArrayList;
import java.util.EnumSet;
import java.util.List;
import java.util.Set;

public class Bins {
    enum Kind {
        SMALL, LARGE, CRATE, PALLET;

        enum Family {
            BOXES(EnumSet.of(SMALL, LARGE)), LOADS(EnumSet.of(CRATE, PALLET));

            private final Set<Kind> members;

            Family(Set<Kind> members) {
                this.members = members;
            }

            Set<Kind> members() {
                return members;
            }
        }

        static Set<Kind> stackable() {
            return EnumSet.of(CRATE, PALLET);
        }

        static List<Long> holderIds() {
            return List.of();
        }
    }

    static final class Kinds {
        static final Set<Kind> LIGHT = Set.of(Kind.SMALL, Kind.LARGE);
    }

    record Request(List<Long> ids) {
    }

    private final EntityManager em;
    private final Registry registry;

    Bins(EntityManager em, Registry registry) {
        this.em = em;
        this.registry = registry;
    }

    List<Long> boxes() {
        return em.createQuery("select b.id from Bin b where b.kind in :kinds", Long.class)
                .setParameter("kinds", Kind.Family.BOXES.members()).getResultList();
    }

    List<Long> stacked() {
        return em.createQuery("select b.id from Bin b where b.kind in :kinds", Long.class)
                .setParameter("kinds", Kind.stackable()).getResultList();
    }

    List<Long> light() {
        return em.createQuery("select b.id from Bin b where b.kind in :kinds", Long.class)
                .setParameter("kinds", Kinds.LIGHT).getResultList();
    }

    List<Long> requested(Request request) {
        if (request.ids().isEmpty() || request.ids().size() > 100) {
            throw new IllegalArgumentException("between 1 and 100 ids");
        }
        return byIds(request.ids());
    }

    private List<Long> byIds(List<Long> ids) {
        return em.createQuery("select b.id from Bin b where b.id in :ids", Long.class)
                .setParameter("ids", ids).getResultList();
    }

    void inBatches(List<Long> all) {
        for (List<Long> batch : registry.partition(all, 500)) {
            touch(batch);
        }
    }

    private void touch(List<Long> ids) {
        em.createQuery("update Bin b set b.seen = true where b.id in :ids").setParameter("ids", ids).executeUpdate();
    }

    List<Long> pageOfOwners(int from, int limit) {
        List<Bin> page = em.createQuery("select b from Bin b order by b.id", Bin.class)
                .setFirstResult(from).setMaxResults(limit).getResultList();
        List<Long> ids = page.stream().map(Bin::id).toList();
        return em.createQuery("select o.id from Owner o where o.bin.id in :ids", Long.class)
                .setParameter("ids", ids).getResultList();
    }

    List<Long> registered() {
        return em.createQuery("select b.id from Bin b where b.id in :ids", Long.class)
                .setParameter("ids", registry.allIds()).getResultList();
    }

    void mixed(Request request, List<Long> other) {
        if (request.ids().size() > 100) {
            throw new IllegalArgumentException("at most 100 ids");
        }
        rename(request.ids());
        rename(other);
    }

    private void rename(List<Long> ids) {
        em.createQuery("update Bin b set b.name = '' where b.id in :ids").setParameter("ids", ids).executeUpdate();
    }

    List<Long> uncalled(List<Long> ids) {
        return em.createQuery("select b.id from Bin b where b.id in :ids", Long.class)
                .setParameter("ids", ids).getResultList();
    }

    List<Long> excluded(List<Long> taken) {
        return em.createQuery("select b.id from Bin b where b.id not in :taken", Long.class)
                .setParameter("taken", taken).getResultList();
    }

    List<Long> contentsOfPage(int limit) {
        List<Bin> page = em.createQuery("select b from Bin b order by b.id", Bin.class).setMaxResults(limit).getResultList();
        List<Long> items = new ArrayList<>();
        page.forEach(bin -> items.addAll(bin.items()));
        return em.createQuery("select i.id from Item i where i.id in :items", Long.class)
                .setParameter("items", items).getResultList();
    }

    List<Long> spread(int limit) {
        List<Bin> page = em.createQuery("select b from Bin b order by b.id", Bin.class).setMaxResults(limit).getResultList();
        List<Long> items = page.stream().flatMap(bin -> bin.items().stream()).toList();
        return em.createQuery("select i.id from Item i where i.id in :items", Long.class)
                .setParameter("items", items).getResultList();
    }

    List<Long> holders() {
        return em.createQuery("select h.id from Holder h where h.id in :ids", Long.class)
                .setParameter("ids", Kind.holderIds()).getResultList();
    }

    void checkedPublic(Request request) {
        if (request.ids().size() > 100) {
            throw new IllegalArgumentException("at most 100 ids");
        }
        archive(request.ids());
    }

    public void archive(List<Long> ids) {
        em.createQuery("update Bin b set b.archived = true where b.id in :ids").setParameter("ids", ids).executeUpdate();
    }

    void referenced(Request request, List<List<Long>> groups) {
        if (request.ids().size() > 100) {
            throw new IllegalArgumentException("at most 100 ids");
        }
        purge(request.ids());
        groups.forEach(this::purge);
    }

    private void purge(List<Long> ids) {
        em.createQuery("delete from Bin b where b.id in :ids").setParameter("ids", ids).executeUpdate();
    }

    List<Long> pageAndMore(int limit, List<Long> extra) {
        List<Bin> page = em.createQuery("select b from Bin b order by b.id", Bin.class).setMaxResults(limit).getResultList();
        List<Long> ids = new ArrayList<>(page.stream().map(Bin::id).toList());
        ids.addAll(extra);
        return em.createQuery("select o.id from Owner o where o.bin.id in :ids", Long.class)
                .setParameter("ids", ids).getResultList();
    }

    interface Registry {
        List<Long> allIds();

        List<List<Long>> partition(List<Long> all, int size);
    }

    record Bin(Long id, List<Long> items) {
    }
}
