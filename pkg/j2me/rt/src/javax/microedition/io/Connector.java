package javax.microedition.io;
import java.io.*;
/** Sem rede neste sistema: toda abertura falha com ConnectionNotFoundException (jogos tratam IOException e seguem offline). */
public class Connector {
    public static final int READ = 1, WRITE = 2, READ_WRITE = 3;
    public static Connection open(String name) throws IOException { throw new ConnectionNotFoundException(name); }
    public static Connection open(String name, int mode) throws IOException { throw new ConnectionNotFoundException(name); }
    public static Connection open(String name, int mode, boolean timeouts) throws IOException { throw new ConnectionNotFoundException(name); }
    public static InputStream openInputStream(String name) throws IOException { throw new ConnectionNotFoundException(name); }
    public static DataInputStream openDataInputStream(String name) throws IOException { throw new ConnectionNotFoundException(name); }
    public static OutputStream openOutputStream(String name) throws IOException { throw new ConnectionNotFoundException(name); }
    public static DataOutputStream openDataOutputStream(String name) throws IOException { throw new ConnectionNotFoundException(name); }
}
