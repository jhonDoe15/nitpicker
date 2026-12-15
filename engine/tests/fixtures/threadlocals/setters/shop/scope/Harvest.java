package shop.scope;

/** Switches steward, notch and brim for one piece of work. */
class Harvest {
    void gather(String name, Runnable work) {
        String saved = Plot.steward();
        Plot.deed(name);
        Shed.nick("north");
        Pail.pour("rain");
        try {
            work.run();
        } finally {
            Plot.deed(saved);
            Shed.nick((String) null);
            Pail.pour(null);
        }
    }
}
