package java.lang;
public final class Short {
    public static final short MIN_VALUE = -32768;
    public static final short MAX_VALUE = 32767;
    private short value;
    public Short(short v) { value = v; }
    public short shortValue() { return value; }
    public int hashCode() { return value; }
    public boolean equals(Object o) { return (o instanceof Short) && ((Short) o).value == value; }
    public String toString() { return Integer.toString(value); }
    public static String toString(short v) { return Integer.toString(v); }
    public static short parseShort(String s) throws NumberFormatException { return parseShort(s, 10); }
    public static short parseShort(String s, int radix) throws NumberFormatException {
        int i = Integer.parseInt(s, radix);
        if (i < -32768 || i > 32767) throw new NumberFormatException();
        return (short) i;
    }
    public static Short valueOf(String s) throws NumberFormatException { return new Short(parseShort(s, 10)); }
}
