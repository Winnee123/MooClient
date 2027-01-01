package moo.agent;

import java.util.ArrayList;
import java.util.List;

/** Isolated inventory screen. Only the fixture's number-key handler changes stacks. */
public final class InventoryToolsTest {
    private static final int REFILL = InventoryTools.REFILL, MANAGER = InventoryTools.INV_MANAGER;

    public static void main(String[] args) {
        check(new InventoryTools(Object.class, Object.class).supported() == 0, "unknown layout");
        refill();
        compact();
        preferences();
        guards();
        manualInput();
        changingInventory();
        System.out.println("InventoryToolsTest passed");
    }

    private static void changingInventory() {
        Game changing = new Game();
        changing.put(9, 32);
        changing.put(36, 2).onRead = () -> Input.focus = false;
        changing.run(REFILL | MANAGER);
        Input.focus = true;
        check(changing.clicks == 0, "lost focus during refill scan");
        Game compact = new Game();
        compact.put(10, 15).onRead = () -> compact.h.bi.c = 1;
        compact.run(MANAGER);
        check(compact.clicks == 0, "selected spare during compaction");
        Game stale = new Game();
        stale.put(9, 40);
        stale.put(36, 2).onRead = () -> stale.put(36, 64);
        stale.run(REFILL);
        check(stale.clicks == 0 && stale.size(36) == 64, "replaced hotbar stack must stay in place");
        Game invalid = new Game();
        invalid.put(9, 40);
        invalid.put(36, 2);
        invalid.h.bi.c = 9;
        invalid.run(REFILL);
        check(invalid.clicks == 0, "incomplete hotbar selection");
    }

    private static void preferences() {
        Game stack = new Game();
        stack.tools.configure(ModuleOptions.parse(java.util.Collections.singletonMap("visual_refill_threshold", "25")));
        stack.put(36, 17);
        stack.put(9, 49);
        stack.run(REFILL);
        check(stack.clicks == 0, "pile above 25% was swapped");
        stack.put(36, 16);
        stack.tick(REFILL, 500);
        check(stack.size(36) == 49 && stack.size(9) == 16, "25% threshold includes exact boundary");
        Game pack = new Game();
        pack.tools.configure(ModuleOptions.parse(java.util.Collections.singletonMap("visual_inv_manager_rows", "1")));
        pack.put(17, 1);
        pack.put(18, 2);
        pack.put(27, 3);
        pack.run(MANAGER);
        pack.tick(MANAGER, 500);
        check(pack.clicks == 2 && pack.size(9) == 1 && pack.size(18) == 2 && pack.size(27) == 3,
                "one row must not pull stacks from the next row");
        pack.tools.configure(ModuleOptions.parse(java.util.Collections.singletonMap("visual_inv_manager_rows", "2")));
        pack.tick(MANAGER, 750);
        check(pack.clicks == 4 && pack.size(10) == 2 && pack.size(27) == 3, "changed row limit");
        pack.tools.configure(ModuleOptions.defaults());
        pack.server.shared = true;
        pack.tick(MANAGER, 1000);
        check(pack.clicks == 4 && pack.size(27) == 3, "row setting cannot authorize a shared game");
    }

    private static void refill() {
        Game g = new Game();
        check(g.tools.supported() == (REFILL | MANAGER), "no chest support");
        g.put(36, 4);
        g.put(9, 8);
        g.put(10, 31);
        g.put(11, 63).item = 2;
        g.put(12, 62).damage = 1;
        g.put(13, 61).tags = 1;
        g.put(14, 65);
        g.tick(REFILL, 0);
        g.tick(REFILL, 199);
        check(g.clicks == 0, "opening delay");
        g.tick(REFILL, 200);
        check(g.size(36) == 31 && g.size(10) == 4 && g.clicks == 1, "best exact match");
        g.tick(REFILL, 500);
        check(g.clicks == 1, "no repeated swaps");
        g.put(10, 64);
        g.tools.release();
        g.tick(REFILL, 800);
        g.tick(0, 1200);
        check(g.clicks == 1, "release and disabled");
    }

    private static void compact() {
        Game g = new Game();
        g.put(0, 5);
        g.put(8, 1);
        g.put(10, 7);
        g.put(13, 12);
        g.put(38, 6);
        g.run(MANAGER);
        check(g.size(9) == 7 && g.size(10) == 0 && g.clicks == 2, "first gap");
        g.tick(MANAGER, 300);
        check(g.clicks == 2, "cadence");
        g.tick(MANAGER, 500);
        g.tick(MANAGER, 750);
        check(g.size(10) == 12 && g.size(13) == 0 && g.clicks == 4, "stable compaction");
        check(g.size(0) == 5 && g.size(8) == 1 && g.size(38) == 6
                && g.size(36) == 0 && g.size(37) == 0, "preserved other slots");

        Game full = new Game();
        for (int i = 37; i < 45; i++) full.put(i, 64);
        full.put(12, 7);
        full.run(MANAGER);
        check(full.clicks == 0, "selected slot cannot be a spare");

        Game interrupted = new Game();
        interrupted.put(12, 17);
        interrupted.closeAfterClick = true;
        interrupted.run(MANAGER);
        check(interrupted.clicks == 1 && interrupted.size(37) == 17
                && interrupted.h.bi.p() == null, "interruption left item safe in spare slot");
    }

    private static void guards() {
        Game world = new Game();
        check(world.tools.privateWorld(world), "private world in HUD");
        world.server.shared = true;
        check(!world.tools.privateWorld(world), "shared game in HUD");
        world.server.shared = false;
        world.privateGame = false;
        check(!world.tools.privateWorld(world), "remote server in HUD");
        blocked(g -> g.privateGame = false);
        blocked(g -> g.server.shared = true);
        blocked(g -> g.server = null);
        blocked(g -> g.h.bi.cursor = new Stack(1));
        blocked(g -> g.h.bk = new Container(g.h.bi));
        blocked(g -> g.h.bj.d = 1);
        blocked(g -> g.m = new Screen(g) {});
        blocked(g -> g.m = null);
        blocked(g -> g.m.h = new Container(g.h.bi));
        blocked(g -> g.slot(9).e = 10);
        blocked(g -> g.slot(36).index = 7);
        blocked(g -> g.slot(10).d = new Inventory());
        blocked(g -> g.h.bj.c.remove(44));
    }

    private static void manualInput() {
        Game g = new Game();
        g.put(36, 2);
        g.put(10, 30);
        g.tick(REFILL, 0);
        Input.focus = false;
        g.tick(REFILL, 300);
        Input.focus = true;
        g.tick(REFILL, 400);
        g.tick(REFILL, 599);
        check(g.clicks == 0, "immediate swap after focus loss");
        Input.button = 0;
        g.tick(REFILL, 600);
        Input.button = -1;
        Input.key = 42;
        g.tick(REFILL, 800);
        check(g.clicks == 0, "manual inventory input ignored");
        Input.key = -1;
        g.tick(REFILL, 1000);
        check(g.clicks == 1, "did not resume after user interaction");

        Game selecting = new Game();
        selecting.put(12, 7);
        selecting.afterClick = () -> selecting.h.bi.c = 1;
        selecting.run(MANAGER);
        check(selecting.clicks == 1 && selecting.size(37) == 7, "swap after manual hotbar selection");
        Game dragging = new Game();
        dragging.put(12, 7);
        dragging.afterClick = () -> Input.button = 1;
        dragging.run(MANAGER);
        check(dragging.clicks == 1 && dragging.size(37) == 7, "swap after manual mouse input");
        Input.button = -1;

        Game interrupted = new Game();
        interrupted.put(12, 10);
        interrupted.afterClick = () -> { throw new IllegalStateException("interrupted swap"); };
        interrupted.run(MANAGER);
        interrupted.put(14, 17);
        interrupted.afterClick = null;
        interrupted.tick(MANAGER, 700);
        interrupted.tick(MANAGER, 1000);
        check(interrupted.clicks == 1 && interrupted.tools.privateWorld(interrupted),
                "interrupted swap retried or disabled other private modules");
        interrupted.m = new Screen(interrupted);
        interrupted.run(MANAGER);
        check(interrupted.clicks == 3, "new inventory could not recover");
    }

    private static void blocked(java.util.function.Consumer<Game> change) {
        Game g = new Game();
        g.put(36, 1);
        g.put(10, 30);
        change.accept(g);
        g.run(REFILL | MANAGER | 131072);
        check(g.clicks == 0, "blocked screen");
    }

    private static void check(boolean ok, String message) {
        if (!ok) throw new AssertionError(message);
    }

    static final class Game {
        final InventoryTools tools = new InventoryTools(Game.class, Player.class, Screen.class,
                Container.class, Slot.class, Input.class);
        public Player h = new Player();
        public Screen m = new Screen(this);
        Server server = new Server();
        boolean privateGame = true, closeAfterClick;
        Runnable afterClick;
        int clicks;
        public boolean F() { return privateGame; }
        public Server G() { return server; }
        Slot slot(int index) { return h.bj.c.get(index); }
        Stack put(int index, int size) { return slot(index).value = new Stack(size); }
        int size(int index) { Stack value = slot(index).value; return value == null ? 0 : value.b; }
        void tick(int enabled, long now) { tools.tick(this, h, m, enabled, now); }
        void run(int enabled) { tick(enabled, 0); tick(enabled, 250); }
    }

    static final class Input {
        static boolean focus = true;
        static int key = -1, button = -1;
        public static boolean isActive() { return focus; }
        public static boolean isKeyDown(int i) { return key == i; }
        public static boolean isButtonDown(int i) { return button == i; }
        public static int getButtonCount() { return 5; }
    }

    static final class Server {
        boolean shared;
        public boolean b() { return shared; }
    }

    static final class Player {
        public Inventory bi = new Inventory();
        public Container bj = new Container(bi), bk = bj;
    }

    static final class Inventory {
        public int c;
        Stack cursor;
        public Stack p() { return cursor; }
    }

    static final class Container {
        public int d;
        public List<Slot> c = new ArrayList<Slot>();
        Container(Inventory inv) { for (int i = 0; i < 45; i++) c.add(new Slot(inv, i)); }
    }

    static final class Slot {
        public Inventory d;
        public int e;
        int index;
        Stack value;
        Slot(Inventory inventory, int index) { d = inventory; e = index; this.index = index % 36; }
        public Stack d() { return value; }
        public boolean a(Inventory owner, int slot) { return d == owner && index == slot; }
    }

    static final class Stack {
        public int b;
        int item = 1, damage, tags;
        Runnable onRead;
        Stack(int count) { b = count; }
        public int c() {
            if (onRead != null) onRead.run();
            return 64;
        }
        public static boolean c(Stack a, Stack b) { return a.item == b.item && a.damage == b.damage; }
        public static boolean a(Stack a, Stack b) { return a.tags == b.tags; }
    }

    static class Screen {
        final Game game;
        public Container h;
        Screen(Game game) { this.game = game; h = game.h.bj; }
        protected void a(Slot source, int index, int button, int mode) {
            check(game.m == this && mode == 2 && button >= 0 && button < 9
                    && index >= 9 && index < 36 && source == game.slot(index), "only number-key swaps");
            Slot bar = game.slot(36 + button);
            Stack temp = bar.value;
            bar.value = source.value;
            source.value = temp;
            game.clicks++;
            if (game.closeAfterClick) game.m = null;
            if (game.afterClick != null) game.afterClick.run();
        }
    }
}
