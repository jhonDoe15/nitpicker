class Crash {
    void appendsToChoose() {
        StringBuilder text = new StringBuilder(2);
        switch (text.append("abcdef").length()) {
            case 1 -> text.append("a");
            default -> text.append("b");
        }
    }
}
