package javax.microedition.lcdui;
/** Base das telas de alto nivel (Alert/List/Form/TextBox): desenhadas por Java sobre Canvas. */
public abstract class Screen extends Canvas {
    String title; Ticker ticker;
    final Font font = Font.getDefaultFont();
    private native CommandListener ferrixListener();
    void fire(Command c) { CommandListener l = ferrixListener(); if (l != null) l.commandAction(c, this); }
    public String getTitle() { return title; }
    public void setTitle(String t) { title = t; repaint(); }
    public Ticker getTicker() { return ticker; }
    public void setTicker(Ticker t) { ticker = t; }
    void fundo(Graphics g) {
        int w = getWidth(), h = getHeight();
        g.setColor(0xFFFFFF); g.fillRect(0, 0, w, h);
        if (title != null) { g.setColor(0x2060C0); g.fillRect(0, 0, w, font.getHeight() + 4); g.setColor(0xFFFFFF); g.drawString(title, 3, 2, Graphics.TOP | Graphics.LEFT); }
    }
    int topo() { return title != null ? font.getHeight() + 6 : 2; }
    /** quebra o texto em linhas que cabem em `larg` pixels */
    String[] quebrar(String s, int larg) {
        if (s == null) return new String[0];
        java.util.Vector v = new java.util.Vector(); int ini = 0, n = s.length();
        while (ini < n) {
            int fim = ini, ult = -1;
            while (fim < n && s.charAt(fim) != '\n' && font.stringWidth(s.substring(ini, fim + 1)) <= larg) { if (s.charAt(fim) == ' ') ult = fim; fim++; }
            if (fim < n && s.charAt(fim) != '\n' && ult > ini) fim = ult + 1;
            else if (fim == ini) fim = ini + 1;
            v.addElement(s.substring(ini, fim));
            if (fim < n && s.charAt(fim) == '\n') fim++;
            ini = fim;
        }
        String[] r = new String[v.size()]; v.copyInto(r); return r;
    }
}
