package moo.agent;

import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;

/** Client-only fixtures. No game, window, hardware input or network is used. */
public final class LocalChestTest {
    public static void main(String[] args) {
        check(new LocalChest(Object.class, Object.class).supported() == 0, "unknown layout");
        transfer(27);
        transfer(54);
        configuredDelay();
        changingWindow();
        guards();
        interruption();
        System.out.println("LocalChestTest passed");
    }

    private static void changingWindow() {
        Game g = new Game();
        g.s.a = null;
        g.tick(0);
        check(g.helper.supported() == LocalChest.CHEST_STEALER, "transient target type disabled future chests");
        g.s.a = Target.BLOCK;
        g.c.mode = null;
        g.tick(50);
        check(g.helper.supported() == LocalChest.CHEST_STEALER, "transient mode disabled future chests");
        g.c.mode = Mode.SURVIVAL;
        g.tick(100);
        g.open(27);
        g.tick(150);
        g.tick(400);
        check(g.clicks == 1, "failed to recover after valid observations");

        Game stale = new Game();
        stale.tick(0);
        stale.open(27);
        stale.tick(50);
        stale.m.h.c.get(1).item.onRead = () -> Input.focus = false;
        stale.tick(300);
        Input.focus = true;
        stale.tick(600);
        check(stale.clicks == 0, "focus lost during validation must disarm the window");
    }

    private static void configuredDelay() {
        Game g = new Game();
        g.helper.configure(ModuleOptions.parse(java.util.Collections.singletonMap("visual_chest_stealer_delay_ms", "450")));
        g.tick(0);
        g.open(27);
        g.tick(50);
        g.tick(499);
        check(g.clicks == 0, "custom opening delay");
        g.tick(500);
        check(g.clicks == 1, "first click at configured delay");
        g.helper.configure(ModuleOptions.parse(java.util.Collections.singletonMap("visual_chest_stealer_delay_ms", "9999")));
        g.tick(1999);
        check(g.clicks == 1, "new delay applies to the currently open chest");
        g.tick(2000);
        check(g.clicks == 2, "delay should be bounded at 1500 ms");
        Game idle = new Game();
        idle.helper.configure(ModuleOptions.parse(java.util.Collections.singletonMap("visual_chest_stealer_delay_ms", "0")));
        idle.tick(0);
        idle.open(27);
        idle.tick(50);
        Input.button = 0;
        idle.tick(250);
        Input.button = -1;
        idle.tick(499);
        check(idle.clicks == 0, "manual input must restart the minimum delay");
        idle.tick(500);
        check(idle.clicks == 1, "minimum delay after manual input");
    }

    private static void transfer(int size) {
        Game g = new Game();
        check(g.helper.supported() == 131072, "flags");
        g.tick(0);
        g.open(size);
        g.f.chest.l = 0;
        g.tick(50);
        g.tick(310);
        check(g.clicks == 0, "must wait for physical opening");
        g.f.chest.l = 1;
        g.tick(350);
        g.tick(599);
        check(g.clicks == 1 && g.last == 1, "first shift-click and delay");
        g.tick(600);
        check(g.clicks == 2 && g.last == size - 1, "second shift-click");
        g.tick(900);
        g.m.h.c.get(2).item = new Stack();
        g.tick(1300);
        check(g.clicks == 2 && g.h.bi.cursor == null, "never re-adopt completed window");
    }

    private static void guards() {
        blocked(g -> g.single = false);
        blocked(g -> g.server.shared = true);
        blocked(g -> g.server = null);
        blocked(g -> g.c.mode = Mode.CREATIVE);
        blocked(g -> g.c.mode = Mode.ADVENTURE);
        blocked(g -> g.c.distance = 5);
        blocked(g -> g.h.alive = false);
        blocked(g -> g.h.spectator = true);
        blocked(g -> g.h.bi.cursor = new Stack());
        blocked(g -> g.h.bi.free = -1);
        blocked(g -> g.s.target = 2);
        blocked(g -> g.s.a = Target.ENTITY);
        blocked(g -> g.h.reachable = false);
        blocked(g -> g.f.state.block.id = 146);
        blocked(g -> g.f.chest = new Chest());
        blocked(g -> g.f.chest.l = 2);
        blocked(g -> g.f.chest.l = 0);
        blocked(g -> g.f = new World());
        blocked(g -> g.h.bk = g.h.bj);
        blocked(g -> g.m.w.type = "minecraft:container");
        blocked(g -> g.m.w.size = 9);
        blocked(g -> g.m.w = new Storage(27));
        blocked(g -> g.m.h.d = 0);
        blocked(g -> g.m.h.c.get(2).index = 9);
        blocked(g -> g.m.h.c.get(27).d = g.m.w);
        blocked(g -> g.m.h.c.get(1).item.b = 65);
        blocked(g -> g.m = new Window(g, 27) {});
        blocked(g -> Input.button = 1);
        blocked(g -> Input.key = 208);
        blocked(g -> Input.focus = false);

        Game existing = new Game();
        existing.open(27);
        existing.tick(0);
        existing.tick(500);
        check(existing.clicks == 0, "already open");
        Game late = new Game();
        late.tick(0);
        late.open(27);
        late.tick(1000);
        late.tick(1400);
        check(late.clicks == 0, "stale observation");
        Game background = new Game();
        background.tick(0);
        background.open(27);
        background.tick(50);
        Input.focus = false;
        background.tick(300);
        Input.focus = true;
        background.tick(700);
        check(background.clicks == 0, "resumed a stale chest after returning to the window");
        Game changed = new Game();
        changed.tick(0);
        changed.open(27);
        changed.tick(50);
        changed.f.unavailable = true;
        changed.tick(300);
        changed.f.unavailable = false;
        changed.tick(600);
        check(changed.clicks == 0 && changed.helper.supported() == 131072,
                "resumed a failed chest or disabled the adapter");
        changed.m = null;
        changed.h.bk = changed.h.bj;
        changed.r = true;
        changed.f.chest.l = 0;
        changed.tick(700);
        changed.open(27);
        changed.tick(750);
        changed.tick(1000);
        check(changed.clicks == 1, "failed to recover after reopening the chest");
    }

    private static void blocked(Consumer<Game> change) {
        Game g = new Game();
        g.tick(0);
        g.open(27);
        change.accept(g);
        g.tick(50);
        g.tick(400);
        check(g.clicks == 0, "unsafe transfer");
    }

    private static void interruption() {
        interrupt(g -> g.server.shared = true);
        interrupt(g -> g.h.bi.cursor = new Stack());
        interrupt(g -> g.m.h.d++);
        interrupt(g -> g.open(27));
        interrupt(g -> g.helper.release());
        interrupt(g -> g.f.chest.l = 0);
        interrupt(g -> Input.key = 35);
        interrupt(g -> Input.button = 0);
        interrupt(g -> g.active = 0);
        interrupt(g -> g.m.h.c.get(1).item = new Stack());
    }

    private static void interrupt(Consumer<Game> change) {
        Game g = new Game();
        g.tick(0);
        g.open(27);
        g.tick(50);
        g.tick(300);
        change.accept(g);
        g.tick(700);
        Input.button = Input.key = -1;
        g.tick(1100);
        check(g.clicks == 1, "continuing after interruption");
    }

    private static void check(boolean ok, String message) {
        if (!ok) throw new AssertionError(message);
    }

    static final class Game {
        final LocalChest helper = new LocalChest(Game.class, Player.class, Window.class,
                Container.class, Slot.class, Storage.class, Chest.class, Input.class, Input.class, Input.class);
        public World f = new World();
        public Player h = new Player();
        public Window m;
        public Controller c = new Controller();
        public boolean r = true;
        public Hit s = new Hit();
        Server server = new Server();
        boolean single = true;
        int clicks, last, active = 131072;
        Game() { Input.focus = true; Input.key = Input.button = -1; }
        public boolean F() { return single; }
        public Server G() { return server; }
        void open(int size) {
            m = new Window(this, size);
            h.bk = m.h;
            f.chest.l = 1;
            r = false;
        }
        void tick(long now) { helper.tick(this, h, m, active, now); }
    }

    static final class Input {
        static boolean focus;
        static int key, button;
        public static boolean isActive() { return focus; }
        public static boolean isKeyDown(int i) { return key == i; }
        public static boolean isButtonDown(int i) { return button == i; }
        public static int getButtonCount() { return 5; }
    }

    enum Mode { SURVIVAL, CREATIVE, ADVENTURE }
    enum Target { BLOCK, ENTITY }
    static final class Server { boolean shared; public boolean b() { return shared; } }
    static final class Controller {
        Mode mode = Mode.SURVIVAL;
        float distance = 4.5f;
        public Mode l() { return mode; }
        public float d() { return distance; }
    }
    static final class Hit {
        Integer target = 1;
        public Target a = Target.BLOCK;
        public Integer a() { return target; }
    }
    static final class World {
        State state = new State();
        Chest chest = new Chest();
        boolean unavailable;
        public State p(Integer pos) {
            if (unavailable) throw new IllegalStateException("changing block");
            return state;
        }
        public Chest s(Integer pos) { return chest; }
    }
    static final class State { Block block = new Block(); public Block c() { return block; } }
    static final class Block { int id = 54; public static int a(Block block) { return block.id; } }
    static final class Chest { public int l; }
    static final class Player {
        public Inventory bi = new Inventory();
        public Object bj = new Object(), bk = bj;
        boolean alive = true, spectator, reachable = true;
        public boolean ai() { return alive; }
        public boolean v() { return spectator; }
        public Hit a(double distance, float partial) { return reachable && distance <= 4.5 ? new Hit() : null; }
    }
    static final class Inventory {
        Stack cursor;
        int free = 2;
        public Stack p() { return cursor; }
        public int j() { return free; }
    }
    static final class Storage {
        String type = "minecraft:chest";
        int size;
        Storage(int size) { this.size = size; }
        public String k() { return type; }
        public int o_() { return size; }
    }
    static final class Stack {
        public int b = 1;
        Runnable onRead;
        public int c() {
            if (onRead != null) onRead.run();
            return 64;
        }
    }
    static final class Slot {
        public Object d;
        public int e;
        int index;
        Stack item;
        Slot(Object inv, int id, int index) { d = inv; e = id; this.index = index; }
        public boolean a(Object inv, int number) { return inv == d && number == index; }
        public Stack d() { return item; }
    }
    static final class Container {
        public List<Slot> c = new ArrayList<Slot>();
        public int d = 4;
        Storage storage;
        public Storage e() { return storage; }
    }
    static class Window {
        public Container h = new Container();
        private final Inventory v;
        private Storage w;
        final Game game;
        Window(Game game, int size) {
            this.game = game;
            v = game.h.bi;
            w = h.storage = new Storage(size);
            for (int i = 0; i < size; i++) h.c.add(new Slot(w, i, i));
            for (int i = 0; i < 36; i++) h.c.add(new Slot(v, size + i, (i + 9) % 36));
            h.c.get(1).item = new Stack();
            h.c.get(size - 1).item = new Stack();
            h.c.get(size).item = new Stack();
        }
        protected void a(Slot slot, int index, int button, int mode) {
            check(slot.d == w && index >= 0 && index < w.size && slot == h.c.get(index)
                    && mode == 1 && button == 0 && slot.item != null, "not a chest shift-click");
            game.clicks++;
            game.last = index;
            slot.item = null;
        }
    }
}
