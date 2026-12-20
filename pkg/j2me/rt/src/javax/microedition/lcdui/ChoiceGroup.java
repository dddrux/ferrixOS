package javax.microedition.lcdui;
public class ChoiceGroup extends Item implements Choice {
    private java.util.Vector txt = new java.util.Vector(), img = new java.util.Vector(); private boolean[] sel = new boolean[0]; private int tipo, cur;
    public ChoiceGroup(String label, int type) { this.label = label; tipo = type; }
    public ChoiceGroup(String label, int type, String[] s, Image[] im) { this(label, type); for (int i = 0; i < s.length; i++) append(s[i], im != null ? im[i] : null); }
    public int size() { return txt.size(); } public String getString(int i) { return (String) txt.elementAt(i); } public Image getImage(int i) { return (Image) img.elementAt(i); }
    private void resize() { boolean[] n = new boolean[txt.size()]; for (int i = 0; i < n.length && i < sel.length; i++) n[i] = sel[i]; sel = n; if (tipo != MULTIPLE && n.length == 1) n[0] = true; }
    public int append(String s, Image im) { txt.addElement(s); img.addElement(im); resize(); return txt.size() - 1; }
    public void insert(int i, String s, Image im) { txt.insertElementAt(s, i); img.insertElementAt(im, i); resize(); }
    public void delete(int i) { txt.removeElementAt(i); img.removeElementAt(i); resize(); } public void deleteAll() { txt.removeAllElements(); img.removeAllElements(); resize(); }
    public void set(int i, String s, Image im) { txt.setElementAt(s, i); img.setElementAt(im, i); }
    public boolean isSelected(int i) { return sel[i]; }
    public int getSelectedIndex() { for (int i = 0; i < sel.length; i++) if (sel[i]) return i; return -1; }
    public int getSelectedFlags(boolean[] a) { int n = 0; for (int i = 0; i < sel.length && i < a.length; i++) { a[i] = sel[i]; if (a[i]) n++; } return n; }
    public void setSelectedIndex(int i, boolean b) { if (tipo != MULTIPLE) for (int k = 0; k < sel.length; k++) sel[k] = false; sel[i] = b || tipo != MULTIPLE; }
    public void setSelectedFlags(boolean[] a) { for (int i = 0; i < sel.length && i < a.length; i++) sel[i] = a[i]; }
    public void setFitPolicy(int p) {} public void setFont(int i, Font f) {}
    int altura(Font f, int w) { return (f.getHeight() + 3) * (txt.size() + (label != null ? 1 : 0)) + 2; }
    void tecla(int a, int k) {
        int n = txt.size(); if (n == 0) return;
        if (a == Canvas.UP) cur = (cur + n - 1) % n; else if (a == Canvas.DOWN) cur = (cur + 1) % n;
        else if (a == Canvas.FIRE) { if (tipo == MULTIPLE) sel[cur] = !sel[cur]; else setSelectedIndex(cur, true); notifyStateChanged(); }
    }
    void desenhar(Graphics g, Font f, int y, int w, boolean fc) {
        g.setColor(0); int lh = f.getHeight() + 3; if (label != null) { g.drawString(label, 4, y + 1, Graphics.TOP | Graphics.LEFT); y += lh; }
        for (int i = 0; i < txt.size(); i++, y += lh) {
            if (fc && i == cur) { g.setColor(0xB0D0FF); g.fillRect(0, y, w, lh); g.setColor(0); }
            g.drawRect(6, y + 2, lh - 6, lh - 6); if (sel[i]) g.fillRect(8, y + 4, lh - 10, lh - 10);
            g.drawString((String) txt.elementAt(i), lh + 6, y + 1, Graphics.TOP | Graphics.LEFT);
        }
    }
}
