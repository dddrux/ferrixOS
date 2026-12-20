package java.lang;
public final class Long {
    public static final long MIN_VALUE = 0x8000000000000000L;
    public static final long MAX_VALUE = 0x7fffffffffffffffL;
    private long value;
    public Long(long v) { value = v; }
    public long longValue() { return value; }
    public int intValue() { return (int) value; }
    public int hashCode() { return (int) (value ^ (value >>> 32)); }
    public boolean equals(Object o) { return (o instanceof Long) && ((Long) o).value == value; }
    public String toString() { return toString(value, 10); }
    public static String toString(long v) { return toString(v, 10); }
    public static String toString(long v, int radix) {
        if (radix < 2 || radix > 36) radix = 10;
        if (v == 0) return "0";
        StringBuffer sb = new StringBuffer();
        boolean neg = v < 0;
        // trabalha com negativos para suportar MIN_VALUE
        if (!neg) v = -v;
        while (v != 0) {
            int d = (int) -(v % radix);
            sb.append(Character.forDigit(d, radix));
            v /= radix;
        }
        if (neg) sb.append('-');
        return sb.reverse().toString();
    }
    public static String toHexString(long v) {
        if (v == 0) return "0";
        StringBuffer sb = new StringBuffer();
        while (v != 0) { sb.append(Character.forDigit((int) (v & 15), 16)); v >>>= 4; }
        return sb.reverse().toString();
    }
    public static long parseLong(String s) throws NumberFormatException { return parseLong(s, 10); }
    public static long parseLong(String s, int radix) throws NumberFormatException {
        if (s == null || s.length() == 0) throw new NumberFormatException();
        int i = 0; boolean neg = false;
        char c0 = s.charAt(0);
        if (c0 == '-') { neg = true; i = 1; } else if (c0 == '+') i = 1;
        if (i >= s.length()) throw new NumberFormatException();
        long r = 0;
        for (; i < s.length(); i++) {
            int d = Character.digit(s.charAt(i), radix);
            if (d < 0) throw new NumberFormatException();
            r = r * radix - d;
        }
        return neg ? r : -r;
    }
    public static Long valueOf(String s) throws NumberFormatException { return new Long(parseLong(s, 10)); }
    public static Long valueOf(String s, int radix) throws NumberFormatException { return new Long(parseLong(s, radix)); }
}
