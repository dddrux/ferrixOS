package javax.microedition.lcdui;
public class TextField extends Item {
    public static final int ANY = 0, EMAILADDR = 1, NUMERIC = 2, PHONENUMBER = 3, URL = 4, DECIMAL = 5, PASSWORD = 0x10000, UNEDITABLE = 0x20000, SENSITIVE = 0x40000, NON_PREDICTIVE = 0x80000, INITIAL_CAPS_WORD = 0x100000, INITIAL_CAPS_SENTENCE = 0x200000;
    String text; int max, cons;
    public TextField(String label, String text, int max, int cons) { this.label = label; this.text = text == null ? "" : text; this.max = max; this.cons = cons; }
    public String getString() { return text; } public void setString(String s) { text = s == null ? "" : s; }
    public int size() { return text.length(); } public int getMaxSize() { return max; } public int setMaxSize(int m) { max = m; return m; }
    public int getConstraints() { return cons; } public void setConstraints(int c) { cons = c; } public void insert(String s, int pos) { text = text.substring(0, pos) + s + text.substring(pos); }
    public void delete(int off, int len) { text = text.substring(0, off) + text.substring(off + len); } public void setChars(char[] c, int o, int l) { text = new String(c, o, l); }
    void tecla(int a, int k) {
        if (k >= 48 && k <= 57 && text.length() < max) text = text + (char) k; else if (k == 42 && (cons & 0xFFFF) == DECIMAL) text = text + '.'; else if (k == -8 && text.length() > 0) text = text.substring(0, text.length() - 1); else return;
        notifyStateChanged();
    }
    int altura(Font f, int w) { return f.getHeight() * 2 + 8; }
    void desenhar(Graphics g, Font f, int y, int w, boolean fc) {
        g.setColor(0); if (label != null) g.drawString(label, 4, y + 2, Graphics.TOP | Graphics.LEFT);
        int by = y + f.getHeight() + 4; g.drawRect(4, by, w - 10, f.getHeight() + 2);
        String s = text; if ((cons & PASSWORD) != 0) { StringBuffer b = new StringBuffer(); for (int i = 0; i < s.length(); i++) b.append('*'); s = b.toString(); }
        g.drawString(s, 6, by + 1, Graphics.TOP | Graphics.LEFT);
    }
}
