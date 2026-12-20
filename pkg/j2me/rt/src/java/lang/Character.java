package java.lang;
public final class Character {
    public static final char MIN_VALUE = '\u0000';
    public static final char MAX_VALUE = '\uffff';
    public static final int MIN_RADIX = 2;
    public static final int MAX_RADIX = 36;
    private char value;
    public Character(char v) { value = v; }
    public char charValue() { return value; }
    public int hashCode() { return value; }
    public boolean equals(Object o) { return (o instanceof Character) && ((Character) o).value == value; }
    public String toString() { return String.valueOf(value); }
    public static boolean isDigit(char c) { return c >= '0' && c <= '9'; }
    public static boolean isUpperCase(char c) { return (c >= 'A' && c <= 'Z') || (c >= 0xC0 && c <= 0xDE && c != 0xD7); }
    public static boolean isLowerCase(char c) { return (c >= 'a' && c <= 'z') || (c >= 0xDF && c <= 0xFF && c != 0xF7); }
    public static boolean isLetter(char c) { return isUpperCase(c) || isLowerCase(c) || (c > 0xFF && c != 0xFFFF && !isWhitespace(c)) ; }
    public static boolean isLetterOrDigit(char c) { return isLetter(c) || isDigit(c); }
    public static boolean isSpace(char c) { return c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\f'; }
    public static boolean isWhitespace(char c) { return isSpace(c) || c == 0x0B || (c >= 0x1C && c <= 0x1F); }
    public static boolean isJavaIdentifierStart(char c) { return isLetter(c) || c == '_' || c == '$'; }
    public static boolean isJavaIdentifierPart(char c) { return isLetterOrDigit(c) || c == '_' || c == '$'; }
    public static char toUpperCase(char c) {
        if (c >= 'a' && c <= 'z') return (char) (c - 32);
        if (c >= 0xE0 && c <= 0xFE && c != 0xF7) return (char) (c - 32);
        if (c == 0xFF) return (char) 0x178;
        return c;
    }
    public static char toLowerCase(char c) {
        if (c >= 'A' && c <= 'Z') return (char) (c + 32);
        if (c >= 0xC0 && c <= 0xDE && c != 0xD7) return (char) (c + 32);
        return c;
    }
    public static char toTitleCase(char c) { return toUpperCase(c); }
    public static int digit(char c, int radix) {
        int d = -1;
        if (c >= '0' && c <= '9') d = c - '0';
        else if (c >= 'a' && c <= 'z') d = c - 'a' + 10;
        else if (c >= 'A' && c <= 'Z') d = c - 'A' + 10;
        return (d >= 0 && d < radix) ? d : -1;
    }
    public static char forDigit(int digit, int radix) {
        if (digit < 0 || digit >= radix || radix < 2 || radix > 36) return '\0';
        return (char) (digit < 10 ? '0' + digit : 'a' + digit - 10);
    }
}
