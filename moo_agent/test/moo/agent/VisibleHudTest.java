package moo.agent;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;

public final class VisibleHudTest {
    private static final int ALL = 0x1ff << 20;
    private static final int NAMES = 1 << 20, BOXES = 1 << 21, ITEMS = 1 << 22;
    private static final int ALERTS = 1 << 23, POINTERS = 1 << 24, PATH = 1 << 25, PING = 1 << 26;
    private static final int BLOCKS = 1 << 27, CHESTS = 1 << 28;

    public static void main(String[] args) {
        VisibleHud hud = new VisibleHud(Game.class, Local.class);
        check(hud.supported() == ALL, "missing fixture bindings " + hud.supported());
        VisibleHud missing = new VisibleHud(Object.class, Object.class);
        check(missing.supported() == 0 && missing.frame(new Object(), new Object(), ALL).isEmpty(), "unsupported");
        check(new VisibleHud(Object.class, Local.class).supported() == PING, "independent ping");
        testCamera(hud);
        testDiagnostics(hud);
        testVisibility(hud);
        testOtherEntities(hud);
        testPath(hud);
        testBlockHits(hud);
        testRenderedChests(hud);
        testLimitsAndPing(hud);
        testPublication();
        System.out.println("VisibleHud tests passed");
    }

    private static void testCamera(VisibleHud hud) {
        Game mc = new Game();
        Player other = new Player();
        other.name = "\u00a7aPl,a y\ner_8\u00e1";
        mc.theWorld.loadedEntityList.add(other);
        check(mc.frame(hud, 0).isEmpty(), "off");
        check(mc.frame(hud, NAMES).equals("player,5000,5000,500,1000,Player_8,100\n"), "centered and sanitized");
        check(mc.frame(hud, BOXES).equals("player,5000,5000,500,1000,Player,100\n"), "boxes without names");
        check(mc.frame(hud, POINTERS).equals(mc.frame(hud, BOXES)), "pointers");
        other.posX = 4;
        mc.timer.renderPartialTicks = 0.5f;
        check(mc.frame(hud, NAMES).startsWith("player,4000,5000,"), "partial ticks");
        check(mc.frame(hud, NAMES).endsWith(",102\n"), "interpolated distance");
        mc.displayWidth = 2000;
        check(mc.frame(hud, NAMES).startsWith("player,4500,5000,250,"), "aspect ratio");
        mc.entityRenderer.fov = 60;
        check(mc.frame(hud, NAMES).startsWith("player,4134,5000,"), "rendered FOV");
        mc.gameSettings.thirdPersonView = 1;
        check(mc.frame(hud, NAMES).isEmpty(), "third person");
        mc.gameSettings.thirdPersonView = 0;
        mc.camera = other;
        check(mc.frame(hud, NAMES).isEmpty(), "detached camera");
        mc.camera = mc.local;
        mc.timer.renderPartialTicks = 1;
        mc.local.rotationYaw = 90;
        other.posX = -10;
        other.posZ = 0;
        check(mc.frame(hud, NAMES).startsWith("player,5000,5000,"), "yaw");
        mc.local.rotationPitch = 90;
        other.posX = 0;
        other.posY = -10;
        check(mc.frame(hud, NAMES).startsWith("player,5000,5000,"), "pitch");
        mc.local.rotationPitch = Float.NaN;
        check(mc.frame(hud, NAMES).isEmpty(), "invalid camera");
    }

    private static void testDiagnostics(VisibleHud hud) {
        Game mc = new Game();
        check(mc.frame(hud, BOXES).isEmpty() && "ok".equals(hud.status()), "empty scene");
        mc.gameSettings.thirdPersonView = 2;
        check(mc.frame(hud, BOXES | PING).startsWith("ping,") && "camera".equals(hud.status()),
                "third person reported independently of ping");
        mc.gameSettings.thirdPersonView = 0;
        mc.entityRenderer.fov = Float.NaN;
        check(mc.frame(hud, BOXES).isEmpty() && "projection".equals(hud.status()), "bad projection");
        mc.entityRenderer.fov = 90;
        Player broken = new Player() {
            @Override boolean isEntityAlive() { throw new IllegalStateException("stale"); }
        };
        mc.theWorld.loadedEntityList.add(broken);
        mc.theWorld.loadedEntityList.add(new Player());
        check(mc.frame(hud, BOXES).startsWith("player,") && "entities".equals(hud.status()),
                "bad entity must not drop later entries");
        mc.theWorld.loadedEntityList.clear();
        Player visible = new Player();
        for (int i = 0; i < 1050; i++) mc.theWorld.loadedEntityList.add(new Entity());
        mc.theWorld.loadedEntityList.add(visible);
        mc.theWorld.playerEntities.add(visible);
        check(mc.frame(hud, BOXES).startsWith("player,") && "ok".equals(hud.status()),
                "players behind many unrelated decorations");
        mc.renderGlobal = null;
        check(mc.frame(hud, BOXES | CHESTS).startsWith("player,") && "blocks".equals(hud.status()),
                "invalid render list independent of players");
        mc.local.held = new Stack();
        mc.local.held.item = null;
        check(mc.frame(hud, BOXES | PATH).startsWith("player,") && "path".equals(hud.status()),
                "invalid stack independent of players");
        mc.local.held = null;
        check(mc.frame(hud, BOXES | PATH).startsWith("player,") && "ok".equals(hud.status()),
                "status must reset each frame");
    }

    private static void testVisibility(VisibleHud hud) {
        Game mc = new Game();
        List<Entity> list = mc.theWorld.loadedEntityList;
        Player enemy = new Player();
        enemy.name = "Hidden";
        list.add(mc.local);
        list.add(enemy);
        enemy.posZ = -1;
        check(mc.frame(hud, NAMES).isEmpty(), "behind");
        enemy.posZ = 10;
        enemy.posX = 14;
        check(mc.frame(hud, BOXES).isEmpty(), "offscreen");
        enemy.posX = 0;
        enemy.eyeBlocked = true;
        check(mc.frame(hud, BOXES).isEmpty(), "eye blocked");
        enemy.eyeBlocked = false;
        mc.theWorld.wall = 5;
        check(mc.frame(hud, BOXES).isEmpty(), "center blocked");
        mc.theWorld.wall = 20;
        enemy.spectator = true;
        check(mc.frame(hud, BOXES).isEmpty(), "spectator");
        enemy.spectator = false;
        enemy.invisible = true;
        check(mc.frame(hud, BOXES).isEmpty(), "invisible");
        enemy.invisible = false;
        enemy.hidden = true;
        check(mc.frame(hud, BOXES).isEmpty(), "hidden to local player");
        enemy.hidden = false;
        enemy.alive = false;
        check(mc.frame(hud, BOXES).isEmpty(), "dead");
        enemy.alive = true;
        enemy.renderDistance = 8;
        check(mc.frame(hud, BOXES).isEmpty(), "too far for renderer");
        enemy.renderDistance = 64;
        enemy.sneaking = true;
        check(mc.frame(hud, NAMES).isEmpty(), "sneak name");
        check(mc.frame(hud, NAMES | BOXES).endsWith(",,100\n"), "no label on sneaking player");
        enemy.sneaking = false;
        enemy.renderName = false;
        check(mc.frame(hud, NAMES).isEmpty(), "name hidden");
        check(!mc.frame(hud, NAMES | BOXES).contains("Hidden"), "name leak");
        enemy.renderName = true;
        check(mc.frame(hud, NAMES).contains("Hidden"), "name visible");
        list.clear();
        check(mc.frame(hud, NAMES).isEmpty(), "no stale samples");
    }

    private static void testOtherEntities(VisibleHud hud) {
        Game mc = new Game();
        EntityItem item = new EntityItem();
        EntityArrow arrow = new EntityArrow();
        item.name = "Red,Dye";
        mc.theWorld.loadedEntityList.add(item);
        mc.theWorld.loadedEntityList.add(arrow);
        mc.theWorld.loadedEntityList.add(new Entity());
        check(mc.frame(hud, ITEMS).equals("item,5000,5000,500,1000,RedDye,100\n"), "item");
        check(mc.frame(hud, ALERTS).isEmpty(), "resting");
        arrow.motionZ = 1;
        check(mc.frame(hud, ALERTS).isEmpty(), "outgoing");
        arrow.motionZ = -1;
        check(mc.frame(hud, ALERTS).equals("projectile,5000,5000,500,1000,Incoming,100\n"), "incoming");
        arrow.motionX = 1;
        check(mc.frame(hud, ALERTS).isEmpty(), "will pass to the side");
        mc.theWorld.wall = 3;
        arrow.motionX = 0;
        check(mc.frame(hud, ALERTS | ITEMS).isEmpty(), "no occluded projectiles or items");
    }

    private static void testPath(VisibleHud hud) {
        Game mc = new Game();
        Local p = mc.local;
        check(mc.frame(hud, PATH).isEmpty(), "empty hand");
        p.held = new Stack();
        p.held.item.id = 261;
        check(mc.frame(hud, PATH).isEmpty(), "idle bow");
        p.using = p.held;
        p.duration = 20;
        check(mc.frame(hud, PATH).split("\n").length == 18, "charged bow");
        mc.theWorld.wall = 5;
        check(mc.frame(hud, PATH).equals("point,5267,5167,0,0,0\n"), "first solid block");
        for (int id : new int[]{332, 344, 368}) {
            p.held.item.id = id;
            check(mc.frame(hud, PATH).split("\n").length == 3, "throwable " + id);
        }
        p.held.item.id = 1;
        check(mc.frame(hud, PATH).isEmpty(), "other item");
    }

    private static void testBlockHits(VisibleHud hud) {
        Game mc = new Game();
        mc.local.posX = 0.5;
        mc.local.posY = 0.5;
        Hit hit = new Hit(new Pos(0, 1, 3));
        mc.theWorld.trace = hit;
        check(mc.frame(hud, BLOCKS).isEmpty(), "no crosshair hit");
        mc.objectMouseOver = hit;
        check(mc.frame(hud, BLOCKS).equals("block,5000,5000,1429,1429,Stone,35\n"), "block under cursor");
        hit.typeOfHit = Kind.ENTITY;
        check(mc.frame(hud, BLOCKS).isEmpty(), "not a block hit");
        hit.typeOfHit = Kind.BLOCK;
        mc.theWorld.trace = new Hit(new Pos(0, 1, 2));
        check(mc.frame(hud, BLOCKS).isEmpty(), "stale block hit");
        mc.theWorld.trace = hit;
        hit.sideHit = null;
        check(mc.frame(hud, BLOCKS).isEmpty(), "missing face");
        check(mc.theWorld.lookups == 1, "unconfirmed block was queried");
    }

    private static void testRenderedChests(VisibleHud hud) {
        Game mc = new Game();
        mc.local.posX = 0.5;
        mc.local.posY = 0.4375;
        World world = mc.theWorld;
        world.state.block.id = 54;
        world.state.block.label = "Chest";
        Pos location = new Pos(0, 1, 4);
        world.trace = new Hit(location);
        TileEntityChest tile = new TileEntityChest();
        tile.pos = location;
        tile.world = world;
        check(mc.frame(hud, CHESTS).isEmpty(), "no renderer entry");
        InfoChunk info = new InfoChunk();
        mc.renderGlobal.renderInfos.add(info);
        info.renderChunk.data.tiles.add(tile);
        check(mc.frame(hud, CHESTS).equals("chest,5000,5000,972,972,Chest,45\n"), "visible chest");
        mc.objectMouseOver = world.trace;
        check(mc.frame(hud, BLOCKS | CHESTS).split("\n").length == 1, "duplicate crosshair label");
        int confirmed = world.lookups;
        world.wall = 2;
        check(mc.frame(hud, CHESTS).isEmpty(), "wall in front of chest");
        world.wall = Double.POSITIVE_INFINITY;
        world.trace = new Hit(new Pos(1, 1, 4));
        check(mc.frame(hud, CHESTS).isEmpty(), "different location");
        world.trace = new Hit(location);
        world.trace.sideHit = null;
        check(mc.frame(hud, CHESTS).isEmpty(), "no face on chest");
        world.trace.sideHit = new Object();
        tile.invalid = true;
        check(mc.frame(hud, CHESTS).isEmpty(), "unloaded chest");
        tile.invalid = false;
        tile.world = new World();
        check(mc.frame(hud, CHESTS).isEmpty(), "stale world");
        tile.world = world;
        mc.local.rotationYaw = 180;
        check(mc.frame(hud, CHESTS).isEmpty(), "outside FOV");
        check(world.lookups == confirmed, "blocked or unrendered chest was queried");
        mc.local.rotationYaw = 0;
        world.state.block.id = 146;
        check(mc.frame(hud, CHESTS).isEmpty(), "trapped chest");
    }

    private static void testLimitsAndPing(VisibleHud hud) {
        Game mc = new Game();
        check(mc.frame(hud, PING).equals("ping,0,0,0,0,76\n"), "own cached latency");
        mc.local.sendQueue.info = null;
        check(mc.frame(hud, PING).isEmpty(), "missing cached ping");
        mc.local.sendQueue.info = new Info();
        for (int i = 0; i < 100; i++) mc.theWorld.loadedEntityList.add(new Player());
        String[] lines = mc.frame(hud, ALL).split("\n");
        check(lines.length == 48 && lines[0].startsWith("ping,"), "row budget");
        for (String line : lines) {
            String[] parts = line.split(",");
            check(parts.length == ("ping".equals(parts[0]) ? 6 : 7), "format");
            for (int i = 1; i <= 4; i++) {
                int v = Integer.parseInt(parts[i]);
                check(v >= 0 && v <= 10000, "normalized range");
            }
        }
    }

    private static void testPublication() {
        Game mc = new Game();
        List<String> sent = new ArrayList<>();
        LocalModules modules = new LocalModules(Game.class, Local.class, Settings.class, (context, bytes) -> {
            check(context == 23 && bytes.length <= 4096, "JNI envelope");
            String text = new String(bytes, StandardCharsets.US_ASCII);
            sent.add(text.substring(text.indexOf('\n') + 1));
            if (sent.size() == 1) return -3;
            if (sent.size() == 2) throw new IllegalStateException("temporary write failure");
            return 0;
        });
        for (int i = 0; i < 5; i++) {
            if (i == 3) mc.theWorld.loadedEntityList.add(new Player());
            modules.tick(23, i * 50L, mc, mc.theWorld, mc.local, mc.gameSettings, null, null, BOXES,
                    i != 4, false, false, false, 1000, 100);
        }
        check(sent.size() == 5, "temporary publication failure must not disarm the HUD");
        check(sent.get(2).equals("status,0,0,0,0,ok\n"), "empty scene heartbeat");
        check(sent.get(3).equals("status,0,0,0,0,ok\nplayer,5000,5000,500,1000,Player,100\n"),
                "live frame protocol");
        check(sent.get(4).isEmpty(), "suspending the HUD clears old rows");
        StringBuilder rowData = new StringBuilder();
        while (rowData.length() < 6000) rowData.append(sent.get(3));
        byte[] packet = LocalModules.packet(1234, rowData.toString());
        check(packet.length <= 4096 && packet.length > 4000 && packet[packet.length - 1] == '\n',
                "JNI boundary must retain complete records");
    }

    static class Entity {
        double posX, posY, posZ = 10, prevPosX, prevPosY, prevPosZ, lastTickPosX, lastTickPosY, lastTickPosZ = 10;
        double motionX, motionY, motionZ, renderDistance = 64;
        float width = 1, height = 2, rotationYaw, rotationPitch, prevRotationYaw, prevRotationPitch;
        boolean alive = true, invisible, hidden, eyeBlocked, sneaking, renderName = true;
        String name = "Test";
        boolean isEntityAlive() { return alive; }
        boolean isInvisible() { return invisible; }
        boolean isInvisibleToPlayer(Player p) { return hidden; }
        boolean isSneaking() { return sneaking; }
        boolean isInRangeToRenderDist(double d) { return d <= renderDistance * renderDistance; }
        String getName() { return name; }
    }

    static class EntityItem extends Entity {}
    static class EntityArrow extends Entity {}
    static class Player extends Entity {
        boolean spectator;
        Object getTeam() { return null; }
        boolean isSpectator() { return spectator; }
        boolean canEntityBeSeen(Entity e) { return !e.eyeBlocked; }
        float getEyeHeight() { return 1; }
    }

    static class Local extends Player {
        Queue sendQueue = new Queue();
        Stack held, using;
        int duration;
        UUID getUniqueID() { return new UUID(1, 2); }
        Stack getCurrentEquippedItem() { return held; }
        Stack getItemInUse() { return using; }
        int getItemInUseDuration() { return duration; }
    }

    static class Info { int getResponseTime() { return 76; } }
    static class Queue {
        Info info = new Info();
        Info getPlayerInfo(UUID key) { return key.equals(new UUID(1, 2)) ? info : null; }
    }
    static class Stack {
        Item item = new Item();
        Item getItem() { return item; }
    }
    static class Item {
        int id;
        static int getIdFromItem(Item item) { return item.id; }
    }
    static class Game {
        int displayWidth = 1000, displayHeight = 1000;
        Local local = new Local();
        Entity camera = local;
        World theWorld = new World();
        Hit objectMouseOver;
        RenderGlobal renderGlobal = new RenderGlobal();
        Timer timer = new Timer();
        Settings gameSettings = new Settings();
        Renderer entityRenderer = new Renderer();
        Game() { local.posZ = 0; }
        Entity getRenderViewEntity() { return camera; }
        Manager getRenderManager() { return new Manager(); }
        String frame(VisibleHud hud, int flags) { return hud.frame(this, local, flags); }
    }
    static class Manager {
        Renderer getEntityRenderObject(Entity e) { return new Renderer(); }
    }
    static class Renderer {
        float fov = 90;
        private float getFOVModifier(float partial, boolean useSettings) { return fov; }
        boolean canRenderName(Entity e) { return e.renderName; }
    }
    static class Timer { float renderPartialTicks = 1; }
    static class Settings { int thirdPersonView; }
    static class Vec3 {
        double z;
        Vec3(double x, double y, double z) { this.z = z; }
    }
    static class World {
        List<Entity> loadedEntityList = new ArrayList<>();
        List<Player> playerEntities = new ArrayList<>();
        double wall = Double.POSITIVE_INFINITY;
        State state = new State();
        Hit trace;
        int lookups;
        public Hit rayTraceBlocks(Vec3 a, Vec3 b) { return b.z >= wall ? new Hit(new Pos(0, 0, 0)) : trace; }
        State getBlockState(Pos pos) { lookups++; return state; }
    }
    enum Kind { BLOCK, ENTITY }
    static class Hit {
        Kind typeOfHit = Kind.BLOCK;
        Object sideHit = new Object();
        Pos pos;
        Hit(Pos pos) { this.pos = pos; }
        Pos getBlockPos() { return pos; }
    }
    static class Pos {
        final int x, y, z;
        Pos(int x, int y, int z) { this.x = x; this.y = y; this.z = z; }
        int getX() { return x; }
        int getY() { return y; }
        int getZ() { return z; }
    }
    static class State {
        Block block = new Block();
        Block getBlock() { return block; }
    }
    static class Block {
        int id = 1;
        String label = "St,o ne";
        static int getIdFromBlock(Block block) { return block.id; }
        String getLocalizedName() { return label; }
    }
    static class RenderGlobal { List<InfoChunk> renderInfos = new ArrayList<>(); }
    static class InfoChunk { Chunk renderChunk = new Chunk(); }
    static class Chunk {
        Compiled data = new Compiled();
        Compiled getCompiledChunk() { return data; }
    }
    static class Compiled {
        List<Tile> tiles = new ArrayList<>();
        List<Tile> getTileEntities() { return tiles; }
    }
    static class Tile {
        Pos pos;
        World world;
        boolean invalid;
        Pos getPos() { return pos; }
        World getWorld() { return world; }
        boolean isInvalid() { return invalid; }
    }
    static class TileEntityChest extends Tile {}
    private static void check(boolean ok, String message) {
        if (!ok) throw new AssertionError(message);
    }
}
