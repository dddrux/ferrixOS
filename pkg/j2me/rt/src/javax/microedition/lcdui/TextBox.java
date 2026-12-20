package javax.microedition.lcdui;
public class TextBox extends Screen {
    private StringBuffer sb; private int max, cons;
    public TextBox(String title, String text, int max, int cons) { this.title = title; sb = new StringBuffer(text == null ? "" : text); this.max = max; this.cons = cons; }
    public String getString() { return sb.toString(); } public void setString(String s) { sb = new StringBuffer(s == null ? "" : s); }
    public int size() { return sb.length(); } public int getMaxSize() { return max; } public int setMaxSize(int m) { max = m; return m; }
    public int getConstraints() { return cons; } public void setConstraints(int c) { cons = c; } public void insert(String s, int p) { sb.insert(p, s); } public void delete(int o, int l) { sb.delete(o, o + l); }
    public int getCaretPosition() { return sb.length(); } public void setChars(char[] c, int o, int l) { sb = new StringBuffer(new String(c, o, l)); }
    protected void keyPressed(int k) {
        if (k >= 48 && k <= 57 && sb.length() < max) sb.append((char) k); else if (k == -8 && sb.length() > 0) sb.setLength(sb.length() - 1); repaint();
    }
    protected void paint(Graphics g) {
        fundo(g); g.setColor(0); String[] l = quebrar(sb.toString(), getWidth() - 8); int y = topo() + 4;
        for (int i = 0; i < l.length; i++) { g.drawString(l[i], 4, y, Graphics.TOP | Graphics.LEFT); y += font.getHeight() + 1; }
    }
}
