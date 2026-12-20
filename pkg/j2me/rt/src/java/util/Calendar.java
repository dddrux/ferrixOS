package java.util;
public class Calendar {
    public static final int ERA = 0, YEAR = 1, MONTH = 2, WEEK_OF_YEAR = 3, WEEK_OF_MONTH = 4, DATE = 5, DAY_OF_MONTH = 5, DAY_OF_YEAR = 6, DAY_OF_WEEK = 7, DAY_OF_WEEK_IN_MONTH = 8, AM_PM = 9, HOUR = 10, HOUR_OF_DAY = 11, MINUTE = 12, SECOND = 13, MILLISECOND = 14;
    public static final int SUNDAY = 1, MONDAY = 2, TUESDAY = 3, WEDNESDAY = 4, THURSDAY = 5, FRIDAY = 6, SATURDAY = 7;
    public static final int JANUARY = 0, FEBRUARY = 1, MARCH = 2, APRIL = 3, MAY = 4, JUNE = 5, JULY = 6, AUGUST = 7, SEPTEMBER = 8, OCTOBER = 9, NOVEMBER = 10, DECEMBER = 11;
    public static final int AM = 0, PM = 1;
    private long time;
    private int[] f = new int[15];
    private boolean ok;
    protected Calendar() { time = System.currentTimeMillis(); }
    public static Calendar getInstance() { return new Calendar(); }
    public static Calendar getInstance(TimeZone z) { return new Calendar(); }
    public final Date getTime() { return new Date(getTimeInMillis()); }
    public final void setTime(Date d) { setTimeInMillis(d.getTime()); }
    public long getTimeInMillis() { if (!ok) { time = compute(); ok = true; } return time; }
    public void setTimeInMillis(long t) { time = t; ok = false; expand(); }
    public void setTimeZone(TimeZone z) {}
    public TimeZone getTimeZone() { return TimeZone.getDefault(); }
    public int get(int field) { if (!ok) { time = compute(); ok = true; expand(); } else if (f[1] == 0) expand(); return f[field]; }
    public void set(int field, int v) {
        if (f[1] == 0) expand();
        if (field == HOUR_OF_DAY) { f[11] = v; } else if (field == HOUR) { f[10] = v; f[11] = f[9] * 12 + v; } else if (field == AM_PM) { f[9] = v; f[11] = v * 12 + f[10]; } else f[field] = v;
        ok = false;
    }
    public void set(int y, int mo, int d) { set(YEAR, y); set(MONTH, mo); set(DAY_OF_MONTH, d); }
    public void set(int y, int mo, int d, int h, int mi) { set(y, mo, d); set(HOUR_OF_DAY, h); set(MINUTE, mi); }
    public void set(int y, int mo, int d, int h, int mi, int s) { set(y, mo, d, h, mi); set(SECOND, s); }
    public void add(int field, int amount) {
        if (f[1] == 0) expand();
        if (field == MILLISECOND) { setTimeInMillis(getTimeInMillis() + amount); }
        else if (field == SECOND) { setTimeInMillis(getTimeInMillis() + amount * 1000L); }
        else if (field == MINUTE) { setTimeInMillis(getTimeInMillis() + amount * 60000L); }
        else if (field == HOUR || field == HOUR_OF_DAY) { setTimeInMillis(getTimeInMillis() + amount * 3600000L); }
        else if (field == DAY_OF_MONTH || field == DAY_OF_YEAR || field == DAY_OF_WEEK) { setTimeInMillis(getTimeInMillis() + amount * 86400000L); }
        else if (field == WEEK_OF_YEAR || field == WEEK_OF_MONTH) { setTimeInMillis(getTimeInMillis() + amount * 604800000L); }
        else if (field == MONTH) { int m = f[2] + amount; f[1] += m / 12; m %= 12; if (m < 0) { m += 12; f[1]--; } f[2] = m; ok = false; }
        else if (field == YEAR) { f[1] += amount; ok = false; }
        getTimeInMillis();
    }
    public boolean before(Object o) { return (o instanceof Calendar) && getTimeInMillis() < ((Calendar) o).getTimeInMillis(); }
    public boolean after(Object o) { return (o instanceof Calendar) && getTimeInMillis() > ((Calendar) o).getTimeInMillis(); }
    public boolean equals(Object o) { return (o instanceof Calendar) && getTimeInMillis() == ((Calendar) o).getTimeInMillis(); }
    public int hashCode() { long t = getTimeInMillis(); return (int) (t ^ (t >>> 32)); }

    private static boolean leap(int y) { return (y % 4 == 0 && y % 100 != 0) || y % 400 == 0; }
    private static final int[] DM = { 31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31 };
    private static int dim(int y, int m) { return (m == 1 && leap(y)) ? 29 : DM[m]; }
    private void expand() {
        long t = time; long days = t / 86400000L; long ms = t % 86400000L;
        if (ms < 0) { ms += 86400000L; days--; }
        int dow = (int) ((days + 4) % 7); if (dow < 0) dow += 7; // 1970-01-01 = quinta
        f[DAY_OF_WEEK] = dow + 1;
        int y = 1970;
        while (true) {
            int yd = leap(y) ? 366 : 365;
            if (days >= yd) { days -= yd; y++; } else if (days < 0) { y--; days += leap(y) ? 366 : 365; } else break;
        }
        f[YEAR] = y; f[DAY_OF_YEAR] = (int) days + 1;
        int m = 0;
        while (days >= dim(y, m)) { days -= dim(y, m); m++; }
        f[MONTH] = m; f[DAY_OF_MONTH] = (int) days + 1;
        int h = (int) (ms / 3600000L); f[HOUR_OF_DAY] = h; f[HOUR] = h % 12; f[AM_PM] = h / 12;
        f[MINUTE] = (int) (ms / 60000L % 60); f[SECOND] = (int) (ms / 1000L % 60); f[MILLISECOND] = (int) (ms % 1000);
        f[WEEK_OF_YEAR] = (f[DAY_OF_YEAR] - 1) / 7 + 1; f[WEEK_OF_MONTH] = (f[DAY_OF_MONTH] - 1) / 7 + 1; f[DAY_OF_WEEK_IN_MONTH] = (f[DAY_OF_MONTH] - 1) / 7 + 1;
    }
    private long compute() {
        int y = f[YEAR], m = f[MONTH];
        y += m / 12; m %= 12; if (m < 0) { m += 12; y--; }
        long days = 0;
        if (y >= 1970) { for (int i = 1970; i < y; i++) days += leap(i) ? 366 : 365; } else { for (int i = y; i < 1970; i++) days -= leap(i) ? 366 : 365; }
        for (int i = 0; i < m; i++) days += dim(y, i);
        days += f[DAY_OF_MONTH] - 1;
        return days * 86400000L + f[HOUR_OF_DAY] * 3600000L + f[MINUTE] * 60000L + f[SECOND] * 1000L + f[MILLISECOND];
    }
}
