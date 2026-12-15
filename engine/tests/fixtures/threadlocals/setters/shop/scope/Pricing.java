package shop.scope;

/** Sets Lookup's value around one piece of work and clears it through the setter in finally. */
class Pricing {
    String price(Runnable work) {
        try {
            Lookup.setCurrent(() -> "list");
            work.run();
            return Lookup.current().get();
        } finally {
            Lookup.setCurrent(null);
        }
    }
}
