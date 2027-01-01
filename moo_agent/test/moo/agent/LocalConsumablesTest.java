package moo.agent;

/** Pure Java fixtures. Tests drive the vanilla-style input and consumption states themselves. */
public final class LocalConsumablesTest {
    private static final int SOUP = LocalConsumables.AUTO_SOUP, POT = LocalConsumables.AUTO_POT;

    public static void main(String[] args) {
        check(new LocalConsumables(Object.class, Object.class, Object.class).supported() == 0, "unknown");
        soup();
        potions();
        preferences();
        manual();
        guards();
        changingTarget();
        changingStack();
        System.out.println("LocalConsumablesTest passed");
    }

    private static void changingStack() {
        Game changed = new Game();
        changed.bar[2].onRead = () -> changed.bar[2].b = 0;
        changed.run(SOUP);
        changed.expect(0, false);
        changed.helper.release();
        changed.expect(0, false);
        Game switched = new Game();
        switched.bar[2].onRead = () -> switched.bar[2] = new Stack(373, 0x2005);
        switched.run(SOUP);
        switched.expect(0, false);
        Game lost = new Game();
        lost.bar[2].onRead = () -> lost.r = false;
        lost.run(SOUP);
        lost.expect(0, false);
        Game replaced = new Game();
        replaced.run(SOUP);
        replaced.expect(2, true);
        replaced.f = new Object();
        replaced.tick(550, SOUP);
        replaced.expect(0, false);
        replaced.tick(1049, SOUP);
        replaced.expect(0, false);
        Game key = new Game();
        Key original = key.t.aw[3];
        key.t.aw[3] = null;
        key.run(SOUP);
        key.expect(0, false);
        key.t.aw[3] = original;
        key.tick(1000, SOUP);
        key.expect(2, true);
        key.tick(1100, 0);
        key.expect(0, false);
    }

    private static void preferences() {
        ModuleOptions selected = ModuleOptions.parse(java.util.Collections.singletonMap("visual_auto_soup_selected_only", "1"));
        Game soup = new Game();
        soup.helper.configure(selected);
        soup.run(SOUP);
        soup.expect(0, false);
        soup.h.bi.c = 2;
        soup.tick(600, SOUP);
        soup.tick(1099, SOUP);
        soup.expect(2, false);
        soup.tick(1100, SOUP);
        soup.expect(2, true);
        soup.helper.release();
        soup.expect(2, false);
        Game pending = new Game();
        pending.run(SOUP);
        pending.expect(2, true);
        pending.helper.configure(selected);
        pending.tick(550, SOUP);
        pending.expect(0, false);
        Game both = new Game();
        both.helper.configure(selected);
        both.h.hp = 8;
        both.bar[6] = new Stack(373, 0x2005);
        both.run(SOUP | POT);
        both.expect(6, true);
        Game potion = new Game();
        potion.helper.configure(ModuleOptions.parse(java.util.Collections.singletonMap("visual_auto_pot_health", "25")));
        potion.h.max = 40;
        potion.h.hp = 10.1f;
        potion.bar[4] = new Stack(373, 0x2025);
        potion.run(POT);
        potion.expect(0, false);
        potion.h.hp = 10;
        potion.tick(550, POT);
        potion.expect(4, true);
        potion.helper.configure(ModuleOptions.parse(java.util.Collections.singletonMap("visual_auto_pot_health", "20")));
        potion.tick(600, POT);
        potion.expect(0, false);
        potion.h.hp = 5;
        potion.server.shared = true;
        potion.tick(1300, POT);
        potion.expect(0, false);
    }

    private static void soup() {
        Game g = new Game();
        check(g.helper.supported() == (SOUP | POT), "mapped helpers");
        g.tick(0, SOUP);
        g.tick(499, SOUP);
        g.expect(0, false);
        g.tick(500, SOUP);
        g.expect(2, true);
        g.h.inUse = g.bar[2];
        g.tick(560, SOUP);
        g.tick(1900, SOUP);
        g.expect(2, true);
        g.h.inUse = null;
        g.bar[2] = new Stack(281, 0);
        g.tick(2100, SOUP);
        g.expect(0, false);
        g.bar[3] = new Stack(282, 0);
        g.tick(3200, SOUP);
        g.expect(0, false);
        g.h.hungry = false;
        g.tick(3300, SOUP);
        g.h.hungry = true;
        g.tick(3700, SOUP);
        g.expect(3, true);
        g.helper.release();
        g.expect(0, false);
    }

    private static void potions() {
        Game g = new Game();
        g.h.hp = 10;
        g.bar[1] = new Stack(373, 0x4005); // splash
        g.bar[3] = new Stack(373, 0x200c); // damage
        g.bar[4] = new Stack(373, 0x2005);
        g.bar[4].tagged = true;
        g.bar[5] = new Stack(373, 0x2025);
        g.bar[5].b = 0;
        g.bar[9] = new Stack(373, 0x2005);
        g.run(POT);
        g.expect(0, false);
        g.bar[8] = new Stack(373, 0x2025);
        g.tick(600, POT | SOUP);
        g.expect(8, true);
        g.h.inUse = g.bar[8];
        g.tick(700, POT | SOUP);
        g.h.hp = 14;
        g.tick(800, POT | SOUP);
        g.expect(0, false);

        Game scaled = new Game();
        scaled.h.max = 30;
        scaled.h.hp = 15.1f;
        scaled.bar[1] = new Stack(373, 0x2005);
        scaled.run(POT);
        scaled.expect(0, false);
        scaled.h.hp = 15;
        scaled.tick(700, POT);
        scaled.expect(1, true);
        scaled.tick(1200, POT);
        scaled.expect(0, false);
    }

    private static void manual() {
        Game g = new Game();
        g.run(SOUP);
        g.h.bi.c = 7;
        g.tick(600, SOUP);
        g.tick(1600, SOUP);
        g.helper.release();
        g.expect(7, false);

        Game same = new Game();
        same.run(SOUP);
        same.t.aw[2].physical = true;
        same.tick(650, SOUP);
        same.expect(2, false);

        Game using = new Game();
        using.run(SOUP);
        using.t.ag.physical = true;
        using.helper.release();
        using.expect(2, true);

        Game queue = new Game();
        queue.run(SOUP);
        queue.t.ag.i = 1;
        queue.tick(600, SOUP);
        queue.expect(0, false);
        check(queue.t.ag.i == 1, "manual press queue consumed");

        Game stopped = new Game();
        stopped.run(SOUP);
        stopped.t.ai.h = true;
        stopped.tick(600, SOUP);
        stopped.expect(0, false);
        check(stopped.t.ai.h, "attack overridden");
    }

    private static void guards() {
        blocked(g -> g.privateGame = false);
        blocked(g -> g.server.shared = true);
        blocked(g -> g.server = null);
        blocked(g -> g.m = new Object());
        blocked(g -> g.r = false);
        blocked(g -> g.s.a = Target.BLOCK);
        blocked(g -> g.s.a = Target.ENTITY);
        blocked(g -> g.h.bA.d = true);
        blocked(g -> g.h.spectator = true);
        blocked(g -> g.h.hp = 0);
        blocked(g -> g.h.hungry = false);
        blocked(g -> g.h.inUse = new Stack(282, 0));
        blocked(g -> g.t.ag.physical = true);
        blocked(g -> g.t.ai.physical = true);
        blocked(g -> g.t.ah.i = 1);
        blocked(g -> g.t.aw[5].h = true);
        blocked(g -> g.bar[2].tagged = true);
        blocked(g -> g.bar[2] = new Stack(413, 0));
        Game g = new Game();
        g.run(0);
        g.expect(0, false);
        g.run(SOUP);
        g.server.shared = true;
        g.tick(600, SOUP);
        g.expect(0, false);
        Game menu = new Game();
        menu.run(SOUP);
        menu.m = new Object();
        menu.tick(600, SOUP);
        menu.expect(0, false);
        Game timeout = new Game();
        timeout.run(SOUP);
        timeout.h.inUse = timeout.bar[2];
        timeout.tick(600, SOUP);
        timeout.tick(3600, SOUP);
        timeout.expect(0, false);
    }

    private static void changingTarget() {
        Game g = new Game();
        g.s.a = Target.BLOCK;
        g.run(SOUP);
        g.s.a = null;
        g.tick(700, SOUP);
        g.s.a = Target.MISS;
        g.tick(750, SOUP);
        g.tick(1199, SOUP);
        g.expect(0, false);
        g.tick(1200, SOUP);
        g.expect(2, true);
        g.h.unavailable = true;
        g.tick(1300, SOUP);
        g.expect(0, false);
        g.h.unavailable = false;
        g.tick(2000, SOUP);
        g.expect(0, false);
        check(g.helper.supported() == (SOUP | POT), "Transient read disabled both modules");
        g.h.hungry = false;
        g.tick(2100, SOUP);
        g.h.hungry = true;
        g.tick(2300, SOUP);
        g.expect(2, true);
    }

    private static void blocked(java.util.function.Consumer<Game> change) {
        Game g = new Game();
        change.accept(g);
        g.run(SOUP);
        g.expect(0, false);
    }

    private static void check(boolean ok, String message) {
        if (!ok) throw new AssertionError(message);
    }

    static final class Game {
        final LocalConsumables helper = new LocalConsumables(Game.class, Player.class, Settings.class);
        public Player h = new Player();
        public Object f = new Object(), m;
        public Settings t = new Settings();
        public boolean r = true;
        public Hit s = new Hit();
        Server server = new Server();
        boolean privateGame = true;
        Stack[] bar = h.bi.a;
        Game() { bar[2] = new Stack(282, 0); }
        public boolean F() { return privateGame; }
        public Server G() { return server; }
        void tick(long now, int enabled) { helper.tick(this, h, t, enabled, now); }
        void run(int enabled) { tick(0, enabled); tick(500, enabled); }
        void expect(int slot, boolean held) {
            check(h.bi.c == slot && t.ag.h == held, "unexpected slot " + h.bi.c + ", use " + t.ag.h);
        }
    }

    static final class Server { boolean shared; public boolean b() { return shared; } }
    enum Target { MISS, BLOCK, ENTITY }
    static final class Hit { public Target a = Target.MISS; }
    static final class Capabilities { public boolean d; }
    static final class Inventory { public int c; public Stack[] a = new Stack[36]; }
    static final class Player {
        public Inventory bi = new Inventory();
        public Capabilities bA = new Capabilities();
        float hp = 20, max = 20;
        boolean hungry = true, spectator, unavailable;
        Stack inUse;
        public boolean ai() { return hp > 0; }
        public boolean v() { return spectator; }
        public Stack bQ() {
            if (unavailable) throw new IllegalStateException("changing item");
            return inUse;
        }
        public boolean j(boolean force) { return force || hungry; }
        public float bn() { return hp; }
        public float bu() { return max; }
    }
    static final class Stack {
        public int b = 1;
        final Item item;
        final int data;
        boolean tagged;
        Runnable onRead;
        Stack(int id, int data) { item = new Item(id); this.data = data; }
        public Item b() { return item; }
        public int i() {
            if (onRead != null) onRead.run();
            return data;
        }
        public boolean n() { return tagged; }
    }
    static final class Item {
        final int id;
        Item(int id) { this.id = id; }
        public static int b(Item item) { return item.id; }
    }
    static final class Key { private boolean h; private int i; boolean physical; }
    static final class Settings {
        public Key ag = new Key(), ai = new Key(), ah = new Key(), aj = new Key();
        public Key[] aw = new Key[9];
        Settings() { for (int i = 0; i < aw.length; i++) aw[i] = new Key(); }
        public static boolean a(Key key) { return key.physical; }
    }
}
