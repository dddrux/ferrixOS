package javax.microedition.lcdui;
public class List extends Screen implements Choice {
    public static final Command SELECT_COMMAND = new Command("", Command.SCREEN, 0);
    private java.util.Vector txt = new java.util.Vector(), img = new java.util.Vector(); private boolean[] sel = new boolean[0];
    private int tipo, foco, topo0; private Command selCmd = SELECT_COMMAND;
    public List(String title, int type) { this.title = title; tipo = type; }
    public List(String title, int type, String[] s, Image[] im) { this(title, type); for (int i = 0; i < s.length; i++) append(s[i], im != null ? im[i] : null); }
    public int size() { return txt.size(); }
    public String getString(int i) { return (String) txt.elementAt(i); }
    public Image getImage(int i) { return (Image) img.elementAt(i); }
    private void resize() { boolean[] n = new boolean[txt.size()]; for (int i = 0; i < n.length && i < sel.length; i++) n[i] = sel[i]; sel = n; if (tipo == EXCLUSIVE && n.length == 1) n[0] = true; }
    public int append(String s, Image im) { txt.addElement(s); img.addElement(im); resize(); repaint(); return txt.size() - 1; }
    public void insert(int i, String s, Image im) { txt.insertElementAt(s, i); img.insertElementAt(im, i); resize(); }
    public void delete(int i) { txt.removeElementAt(i); img.removeElementAt(i); resize(); if (foco >= txt.size()) foco = Math.max(0, txt.size() - 1); }
    public void deleteAll() { txt.removeAllElements(); img.removeAllElements(); resize(); foco = 0; }
    public void set(int i, String s, Image im) { txt.setElementAt(s, i); img.setElementAt(im, i); }
    public boolean isSelected(int i) { return tipo == IMPLICIT ? i == foco : sel[i]; }
    public int getSelectedIndex() { if (tipo == MULTIPLE) return -1; if (tipo == IMPLICIT) return txt.size() == 0 ? -1 : foco; for (int i = 0; i < sel.length; i++) if (sel[i]) return i; return -1; }
    public int getSelectedFlags(boolean[] a) { int n = 0; for (int i = 0; i < sel.length && i < a.length; i++) { a[i] = isSelected(i); if (a[i]) n++; } return n; }
    public void setSelectedIndex(int i, boolean b) { if (tipo == IMPLICIT) { foco = i; return; } if (tipo == EXCLUSIVE) { for (int k = 0; k < sel.length; k++) sel[k] = false; } sel[i] = b || tipo == EXCLUSIVE; }
    public void setSelectedFlags(boolean[] a) { for (int i = 0; i < sel.length && i < a.length; i++) sel[i] = a[i]; }
    public void setSelectCommand(Command c) { selCmd = c; }
    public void setFitPolicy(int p) {} public int getFitPolicy() { return 0; } public void setFont(int i, Font f) {} public Font getFont(int i) { return font; }
    protected void keyPressed(int k) {
        int a = getGameAction(k), n = txt.size(); if (n == 0) return;
        if (a == UP || k == -1) foco = (foco + n - 1) % n; else if (a == DOWN || k == -2) foco = (foco + 1) % n;
        else if (a == FIRE || k == -5) {
            if (tipo == IMPLICIT) fire(selCmd); else if (tipo == EXCLUSIVE) { for (int i = 0; i < n; i++) sel[i] = false; sel[foco] = true; } else sel[foco] = !sel[foco];
        }
        repaint();
    }
    protected void keyRepeated(int k) { keyPressed(k); }
    protected void paint(Graphics g) {
        fundo(g); int h = getHeight(), w = getWidth(), lh = font.getHeight() + 6, y0 = topo(), vis = Math.max(1, (h - y0) / lh);
        if (foco < topo0) topo0 = foco; if (foco >= topo0 + vis) topo0 = foco - vis + 1;
        for (int i = topo0; i < txt.size() && i < topo0 + vis; i++) {
            int y = y0 + (i - topo0) * lh; boolean f = i == foco;
            if (f) { g.setColor(0xB0D0FF); g.fillRect(0, y, w, lh); }
            g.setColor(0); int x = 4;
            if (tipo != IMPLICIT) { g.drawRect(x, y + 3, lh - 7, lh - 7); if (sel[i]) g.fillRect(x + 2, y + 5, lh - 11, lh - 11); x += lh; }
            Image im = (Image) img.elementAt(i); if (im != null) { g.drawImage(im, x, y + 2, Graphics.TOP | Graphics.LEFT); x += im.getWidth() + 3; }
            g.drawString((String) txt.elementAt(i), x, y + 3, Graphics.TOP | Graphics.LEFT);
        }
    }
}
