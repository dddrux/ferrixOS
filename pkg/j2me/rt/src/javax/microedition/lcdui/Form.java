package javax.microedition.lcdui;
public class Form extends Screen {
    private java.util.Vector it = new java.util.Vector(); private ItemStateListener isl; private int foco, rolagem;
    public Form(String title) { this.title = title; }
    public Form(String title, Item[] items) { this(title); for (int i = 0; i < items.length; i++) append(items[i]); }
    public int append(Item i) { it.addElement(i); i.form = this; repaint(); return it.size() - 1; }
    public int append(String s) { return append(new StringItem(null, s)); }
    public int append(Image im) { return append(new ImageItem(null, im, 0, null)); }
    public void insert(int p, Item i) { it.insertElementAt(i, p); i.form = this; } public void set(int p, Item i) { it.setElementAt(i, p); i.form = this; }
    public void delete(int p) { it.removeElementAt(p); } public void deleteAll() { it.removeAllElements(); foco = 0; }
    public int size() { return it.size(); } public Item get(int p) { return (Item) it.elementAt(p); }
    public void setItemStateListener(ItemStateListener l) { isl = l; }
    void mudou(Item i) { if (isl != null) isl.itemStateChanged(i); repaint(); }
    private void mover(int d) { int n = it.size(); for (int k = 1; k <= n; k++) { int j = ((foco + d * k) % n + n) % n; if (get(j).foco()) { foco = j; return; } } }
    protected void keyPressed(int k) {
        int n = it.size(); if (n == 0) return; int a = getGameAction(k);
        Item f = get(Math.min(foco, n - 1));
        if (f.foco() && (f instanceof ChoiceGroup || f instanceof Gauge || f instanceof TextField) && (a == FIRE || a == LEFT || a == RIGHT || (k >= 42 && k <= 57) || k == -8 || (a == UP && f instanceof ChoiceGroup) || (a == DOWN && f instanceof ChoiceGroup))) f.tecla(a, k);
        else if (a == UP) mover(-1); else if (a == DOWN) mover(1); else if (a == FIRE && f.foco()) f.ativar();
        repaint();
    }
    protected void keyRepeated(int k) { keyPressed(k); }
    protected void paint(Graphics g) {
        fundo(g); int w = getWidth(), h = getHeight(), y = topo() - rolagem, n = it.size();
        if (n > 0 && foco >= n) foco = n - 1;
        int ya = topo();
        for (int i = 0; i < n; i++) {
            Item x = get(i); int ih = x.altura(font, w);
            if (i == foco) { if (y + ih > h) rolagem += y + ih - h + 2; else if (y < ya) rolagem -= ya - y; }
            y += ih;
        }
        y = ya - rolagem;
        for (int i = 0; i < n; i++) {
            Item x = get(i); int ih = x.altura(font, w);
            if (y + ih > ya && y < h) { if (i == foco && x.foco()) { g.setColor(0xE0ECFF); g.fillRect(0, y, w, ih); } x.desenhar(g, font, y, w, i == foco); }
            y += ih;
        }
    }
}
