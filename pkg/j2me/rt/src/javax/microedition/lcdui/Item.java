package javax.microedition.lcdui;
public abstract class Item {
    public static final int LAYOUT_DEFAULT = 0, LAYOUT_LEFT = 1, LAYOUT_RIGHT = 2, LAYOUT_CENTER = 3, PLAIN = 0, HYPERLINK = 1, BUTTON = 2;
    String label; Command def; ItemCommandListener icl; java.util.Vector cmds = new java.util.Vector(); Form form;
    public String getLabel() { return label; } public void setLabel(String l) { label = l; }
    public void addCommand(Command c) { cmds.addElement(c); } public void removeCommand(Command c) { cmds.removeElement(c); }
    public void setDefaultCommand(Command c) { def = c; if (c != null && !cmds.contains(c)) cmds.addElement(c); }
    public void setItemCommandListener(ItemCommandListener l) { icl = l; }
    public void setLayout(int l) {} public int getLayout() { return 0; } public void setPreferredSize(int w, int h) {} public void notifyStateChanged() { if (form != null) form.mudou(this); }
    int altura(Font f, int w) { return f.getHeight() + 4; }
    boolean foco() { return true; }
    void tecla(int a, int k) {}
    void ativar() { if (icl != null && def != null) icl.commandAction(def, this); }
    abstract void desenhar(Graphics g, Font f, int y, int w, boolean foco);
}
