class OtherTags {
    void named(StringBuilder b, String text) { b.append(Tags.OPEN); b.append(text); }
    void plain(StringBuilder b, String text) { b.append(Tags.PLAIN); b.append(text); }
}
